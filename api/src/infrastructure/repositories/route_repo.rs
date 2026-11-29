//! Route repository implementation using SQLx.

use async_trait::async_trait;
use sqlx::{PgPool, Row};
use uuid::Uuid;

use super::route_coverage;
use crate::domain::entities::{
    ApiError, BlockedReason, DestinationFormat, Result, Route, RouteProperties, RouteStatus,
    RoutingPolicy, RoutingTerminal,
};
use crate::domain::traits::{PaginatedResult, RouteFilters, RouteInfo, RouteRepository};

/// PostgreSQL route repository.
pub struct PgRouteRepository {
    pool: PgPool,
}

impl PgRouteRepository {
    pub fn new(pool: PgPool) -> Self {
        Self { pool }
    }

    /// Map database row to Route entity.
    fn map_row(row: &sqlx::postgres::PgRow) -> Result<Route> {
        let id: Uuid = row.try_get("id").map_err(|e| ApiError::internal(e.to_string()))?;
        let switch: String = row.try_get("switch").unwrap_or_default();
        let link: String = row.try_get("link").unwrap_or_default();
        let dest: Option<String> = row.try_get("dest").ok();
        let dest_format_str: String = row.try_get("dest_format").unwrap_or_else(|_| "Http".to_string());
        let code: Option<i32> = row.try_get("code").ok();
        let ttl: Option<i64> = row.try_get("ttl").ok();
        let status_str: String = row.try_get("status").unwrap_or_else(|_| "Active".to_string());
        let terminal_str: String = row.try_get("terminal").unwrap_or_else(|_| "External".to_string());
        let policy_json: String = row.try_get("policy_json").unwrap_or_else(|_| r#"{"type":"Basic"}"#.to_string());
        let _properties_id: Option<Uuid> = row.try_get("properties_id").ok();
        let domain_id: Option<Uuid> = row.try_get("domain_id").ok();

        // Parse properties from joined columns
        let properties = RouteProperties {
            route_id: row.try_get::<Uuid, _>("prop_route_id").ok().map(|u| u.to_string()),
            domain_id: row.try_get::<Option<Uuid>, _>("prop_domain_id").ok().flatten().map(|u| u.to_string()),
            owner_id: row.try_get("owner_id").ok(),
            creator_id: row.try_get("creator_id").ok(),
            workspace_id: row.try_get("workspace_id").ok(),
            scripts: row
                .try_get::<String, _>("scripts_json")
                .ok()
                .and_then(|s| serde_json::from_str(&s).ok()),
            tags: row
                .try_get::<String, _>("tags_json")
                .ok()
                .and_then(|s| serde_json::from_str(&s).ok()),
            custom: row
                .try_get::<String, _>("custom_json")
                .ok()
                .and_then(|s| serde_json::from_str(&s).ok()),
            native: row
                .try_get::<String, _>("native_json")
                .ok()
                .and_then(|s| serde_json::from_str(&s).ok()),
            bundling: row
                .try_get::<String, _>("bundling_json")
                .ok()
                .and_then(|s| serde_json::from_str(&s).ok()),
            qr_settings: row
                .try_get::<String, _>("qr_settings_json")
                .ok()
                .and_then(|s| serde_json::from_str(&s).ok()),
            opengraph: row.try_get("opengraph").unwrap_or(false),
            allow_debug: row.try_get("allow_debug").unwrap_or(false),
            conversion_opt_out: row.try_get("conversion_opt_out").unwrap_or(false),
            track_conversions: row.try_get("track_conversions").unwrap_or(false),
        };

        let dest_format = match dest_format_str.as_str() {
            "Native" => DestinationFormat::Native,
            _ => DestinationFormat::Http,
        };

        let terminal = match terminal_str.as_str() {
            "Internal" => RoutingTerminal::Internal,
            "Middleware" => RoutingTerminal::Middleware,
            _ => RoutingTerminal::External,
        };

        let status = match status_str.as_str() {
            "Blocked" => RouteStatus::Blocked(BlockedReason::Unknown),
            _ => RouteStatus::Active,
        };

        let policy: RoutingPolicy = serde_json::from_str(&policy_json).unwrap_or_default();

        Ok(Route {
            id,
            switch,
            link,
            dest,
            dest_format,
            code: code.map(|c| c as u16),
            ttl: ttl.map(|t| t as u64),
            status,
            terminal,
            policy,
            properties,
            domain_id,
        })
    }

    /// Parse a route's loosely-typed `workspace_id` property into a UUID,
    /// if it's set and valid. `route_properties.workspace_id` is a plain
    /// text column (not an FK), so this is best-effort: an empty/garbage
    /// value just means the route isn't counted against any workspace.
    fn parse_workspace_id(workspace_id: &Option<String>) -> Option<Uuid> {
        workspace_id.as_deref().and_then(|s| Uuid::parse_str(s).ok())
    }

    /// Apply a route-count delta to a domain's stats row. A plain `UPDATE`
    /// (not an upsert) by design: every real domain gets a `domain_stats`
    /// row at creation time (and the initial migration backfilled existing
    /// ones), so a missing row means a stale/invalid id - safe to no-op
    /// rather than risk aborting the caller's transaction on an INSERT's FK
    /// violation.
    async fn adjust_domain_stats(
        tx: &mut sqlx::Transaction<'_, sqlx::Postgres>,
        domain_id: Uuid,
        route_delta: i64,
    ) -> Result<()> {
        sqlx::query(
            "UPDATE domain_stats SET route_count = route_count + $2, updated_at = NOW() WHERE domain_id = $1",
        )
        .bind(domain_id)
        .bind(route_delta)
        .execute(&mut **tx)
        .await
        .map_err(|e| ApiError::internal(e.to_string()))?;
        Ok(())
    }

    /// Apply a route-count delta to a workspace's stats row, attributing
    /// the same magnitude to the active or blocked bucket depending on
    /// `is_active`. Same plain-`UPDATE`, no-op-if-missing rationale as
    /// `adjust_domain_stats`.
    async fn adjust_workspace_route_stats(
        tx: &mut sqlx::Transaction<'_, sqlx::Postgres>,
        workspace_id: Uuid,
        route_delta: i64,
        is_active: bool,
    ) -> Result<()> {
        sqlx::query(
            r#"
            UPDATE workspace_stats
            SET route_count = route_count + $2,
                active_route_count = active_route_count + CASE WHEN $3 THEN $2 ELSE 0 END,
                blocked_route_count = blocked_route_count + CASE WHEN $3 THEN 0 ELSE $2 END,
                updated_at = NOW()
            WHERE workspace_id = $1
            "#,
        )
        .bind(workspace_id)
        .bind(route_delta)
        .bind(is_active)
        .execute(&mut **tx)
        .await
        .map_err(|e| ApiError::internal(e.to_string()))?;
        Ok(())
    }
}

#[async_trait]
impl RouteRepository for PgRouteRepository {
    async fn get_by_id(&self, id: Uuid) -> Result<Option<Route>> {
        let row = sqlx::query(
            r#"
            SELECT r.*,
                   p.id as properties_id, p.route_id as prop_route_id, p.domain_id as prop_domain_id,
                   p.owner_id, p.creator_id, p.workspace_id,
                   p.scripts_json, p.tags_json, p.custom_json, p.native_json,
                   p.bundling_json, p.qr_settings_json, p.opengraph, p.allow_debug, p.conversion_opt_out, p.track_conversions
            FROM routes r
            LEFT JOIN route_properties p ON r.id = p.route_id
            WHERE r.id = $1
            "#,
        )
        .bind(id)
        .fetch_optional(&self.pool)
        .await
        .map_err(|e| ApiError::internal(e.to_string()))?;

        match row {
            Some(r) => Ok(Some(Self::map_row(&r)?)),
            None => Ok(None),
        }
    }

    async fn get_route_info_by_ids(&self, ids: &[Uuid]) -> Result<Vec<RouteInfo>> {
        if ids.is_empty() {
            return Ok(Vec::new());
        }

        let rows = sqlx::query(
            r#"
            SELECT r.id, r.link, d.name as domain_name
            FROM routes r
            LEFT JOIN route_domains d ON r.domain_id = d.id
            WHERE r.id = ANY($1)
            "#,
        )
        .bind(ids)
        .fetch_all(&self.pool)
        .await
        .map_err(|e| ApiError::internal(e.to_string()))?;

        Ok(rows
            .iter()
            .filter_map(|row| {
                let id: Uuid = row.try_get("id").ok()?;
                let link: String = row.try_get("link").ok()?;
                let domain_name: Option<String> = row.try_get("domain_name").ok();
                Some(RouteInfo { id, link, domain_name })
            })
            .collect())
    }

    async fn get_by_domain_and_path<'a>(
        &self,
        domain: &str,
        path: &str,
        switch: Option<&'a str>,
    ) -> Result<Option<Route>> {
        let switch_val = switch.unwrap_or("main");

        let row = sqlx::query(
            r#"
            SELECT r.*,
                   p.id as properties_id, p.route_id as prop_route_id, p.domain_id as prop_domain_id,
                   p.owner_id, p.creator_id, p.workspace_id,
                   p.scripts_json, p.tags_json, p.custom_json, p.native_json,
                   p.bundling_json, p.qr_settings_json, p.opengraph, p.allow_debug, p.conversion_opt_out, p.track_conversions
            FROM routes r
            LEFT JOIN route_properties p ON r.id = p.route_id
            JOIN route_domains d ON r.domain_id = d.id
            WHERE LOWER(d.name) = LOWER($1) AND r.link = $2 AND r.switch = $3
            "#,
        )
        .bind(domain)
        .bind(path)
        .bind(switch_val)
        .fetch_optional(&self.pool)
        .await
        .map_err(|e| ApiError::internal(e.to_string()))?;

        match row {
            Some(r) => Ok(Some(Self::map_row(&r)?)),
            None => Ok(None),
        }
    }

    async fn list(
        &self,
        page: i32,
        page_size: i32,
        filters: RouteFilters,
    ) -> Result<PaginatedResult<Route>> {
        let offset = (page - 1) * page_size;

        // Build query with optional filters using COALESCE pattern
        // This avoids dynamic parameter binding issues
        let count_row = sqlx::query(
            r#"
            SELECT COUNT(*) as count
            FROM routes r
            LEFT JOIN route_properties p ON r.id = p.route_id
            WHERE r.switch = 'main'
              AND ($1::text IS NULL OR r.status = $1)
              AND ($2::text IS NULL OR p.owner_id = $2)
              AND ($3::text IS NULL OR p.workspace_id = $3)
              AND ($4::uuid IS NULL OR r.domain_id = $4)
              AND ($5::text IS NULL OR r.link ILIKE $5 OR r.dest ILIKE $5)
              AND ($6::uuid[] IS NULL OR r.id = ANY($6))
            "#,
        )
        .bind(filters.status.as_deref())
        .bind(filters.owner_id.as_deref())
        .bind(filters.workspace_id.as_deref())
        .bind(filters.domain_id)
        .bind(filters.search.as_ref().map(|s| format!("%{}%", s)))
        .bind(filters.ids.as_deref())
        .fetch_one(&self.pool)
        .await
        .map_err(|e| {
            tracing::error!("Failed to count routes: {}", e);
            ApiError::internal(e.to_string())
        })?;

        let total_count: i64 = count_row.try_get("count").unwrap_or(0);

        // Data query
        let rows = sqlx::query(
            r#"
            SELECT r.*,
                   p.id as properties_id, p.route_id as prop_route_id, p.domain_id as prop_domain_id,
                   p.owner_id, p.creator_id, p.workspace_id,
                   p.scripts_json, p.tags_json, p.custom_json, p.native_json,
                   p.bundling_json, p.qr_settings_json, p.opengraph, p.allow_debug, p.conversion_opt_out, p.track_conversions
            FROM routes r
            LEFT JOIN route_properties p ON r.id = p.route_id
            WHERE r.switch = 'main'
              AND ($1::text IS NULL OR r.status = $1)
              AND ($2::text IS NULL OR p.owner_id = $2)
              AND ($3::text IS NULL OR p.workspace_id = $3)
              AND ($4::uuid IS NULL OR r.domain_id = $4)
              AND ($5::text IS NULL OR r.link ILIKE $5 OR r.dest ILIKE $5)
              AND ($6::uuid[] IS NULL OR r.id = ANY($6))
            ORDER BY r.created_at DESC
            LIMIT $7 OFFSET $8
            "#,
        )
        .bind(filters.status.as_deref())
        .bind(filters.owner_id.as_deref())
        .bind(filters.workspace_id.as_deref())
        .bind(filters.domain_id)
        .bind(filters.search.as_ref().map(|s| format!("%{}%", s)))
        .bind(filters.ids.as_deref())
        .bind(page_size)
        .bind(offset)
        .fetch_all(&self.pool)
        .await
        .map_err(|e| {
            tracing::error!("Failed to list routes: {}", e);
            ApiError::internal(e.to_string())
        })?;

        let routes: Vec<Route> = rows
            .iter()
            .filter_map(|r| Self::map_row(r).ok())
            .collect();

        Ok(PaginatedResult::new(routes, total_count, page, page_size))
    }

    async fn create(&self, route: &Route) -> Result<Route> {
        let mut tx = self.pool.begin().await.map_err(|e| ApiError::internal(e.to_string()))?;
        route_coverage::lock_for_route(&mut tx, route.properties.workspace_id.as_deref()).await?;

        // Insert route
        let policy_json = serde_json::to_string(&route.policy).unwrap_or_default();

        sqlx::query(
            r#"
            INSERT INTO routes (id, switch, link, dest, dest_format, code, ttl, status, terminal, policy_json, domain_id)
            VALUES ($1, $2, $3, $4, $5, $6, $7, $8, $9, $10, $11)
            "#,
        )
        .bind(route.id)
        .bind(&route.switch)
        .bind(&route.link)
        .bind(&route.dest)
        .bind(format!("{:?}", route.dest_format))
        .bind(route.code.map(|c| c as i32))
        .bind(route.ttl.map(|t| t as i64))
        .bind(route.status.as_str())
        .bind(format!("{:?}", route.terminal))
        .bind(&policy_json)
        .bind(route.domain_id)
        .execute(&mut *tx)
        .await
        .map_err(|e| ApiError::internal(e.to_string()))?;

        // Insert properties
        let scripts_json = serde_json::to_string(&route.properties.scripts).unwrap_or_else(|_| "[]".to_string());
        let tags_json = serde_json::to_string(&route.properties.tags).unwrap_or_else(|_| "[]".to_string());
        let custom_json = serde_json::to_string(&route.properties.custom).unwrap_or_else(|_| "{}".to_string());
        let native_json = serde_json::to_string(&route.properties.native).unwrap_or_else(|_| "{}".to_string());
        let bundling_json = serde_json::to_string(&route.properties.bundling).unwrap_or_else(|_| "{}".to_string());
        let qr_settings_json = serde_json::to_string(&route.properties.qr_settings).unwrap_or_else(|_| "null".to_string());

        sqlx::query(
            r#"
            INSERT INTO route_properties (id, route_id, domain_id, owner_id, creator_id, workspace_id,
                scripts_json, tags_json, custom_json, native_json, bundling_json, qr_settings_json,
                opengraph, allow_debug, conversion_opt_out)
            VALUES ($1, $2, $3, $4, $5, $6, $7, $8, $9, $10, $11, $12, $13, $14, $15)
            "#,
        )
        .bind(Uuid::new_v4())
        .bind(route.id)
        .bind(route.domain_id)
        .bind(&route.properties.owner_id)
        .bind(&route.properties.creator_id)
        .bind(&route.properties.workspace_id)
        .bind(&scripts_json)
        .bind(&tags_json)
        .bind(&custom_json)
        .bind(&native_json)
        .bind(&bundling_json)
        .bind(&qr_settings_json)
        .bind(route.properties.opengraph)
        .bind(route.properties.allow_debug)
        .bind(route.properties.conversion_opt_out)
        .execute(&mut *tx)
        .await
        .map_err(|e| ApiError::internal(e.to_string()))?;
        route_coverage::refresh_route(&mut tx, route.id).await?;

        // Keep workspace_stats/domain_stats in sync in the same transaction
        // as the insert. Only "main" rows are counted - a route's family
        // (conditional branches) share one DB row per `create()` call, but
        // the `switch` column can still carry a non-"main" value for other
        // cases, and list()/count_by_domain()/count_by_workspace() all
        // filter on switch = 'main' too, so stats must match that.
        if route.switch == "main" {
            if let Some(domain_id) = route.domain_id {
                Self::adjust_domain_stats(&mut tx, domain_id, 1).await?;
            }
            if let Some(workspace_id) = Self::parse_workspace_id(&route.properties.workspace_id) {
                Self::adjust_workspace_route_stats(&mut tx, workspace_id, 1, route.status.is_active())
                    .await?;
            }
        }

        tx.commit().await.map_err(|e| ApiError::internal(e.to_string()))?;

        // Return the created route
        self.get_by_id(route.id)
            .await?
            .ok_or_else(|| ApiError::internal("Failed to retrieve created route"))
    }

    async fn update(&self, route: &Route) -> Result<Route> {
        let mut tx = self.pool.begin().await.map_err(|e| ApiError::internal(e.to_string()))?;
        route_coverage::lock_for_route(&mut tx, route.properties.workspace_id.as_deref()).await?;

        // Snapshot the prior switch/status/workspace so the stats delta
        // below reflects what's actually changing, not just the new state.
        let prior = sqlx::query(
            "SELECT r.switch, r.status, p.workspace_id FROM routes r \
             LEFT JOIN route_properties p ON p.route_id = r.id WHERE r.id = $1 FOR UPDATE OF r",
        )
        .bind(route.id)
        .fetch_optional(&mut *tx)
        .await
        .map_err(|e| ApiError::internal(e.to_string()))?;

        let policy_json = serde_json::to_string(&route.policy).unwrap_or_default();

        sqlx::query(
            r#"
            UPDATE routes
            SET dest = $2, dest_format = $3, code = $4, ttl = $5, status = $6,
                terminal = $7, policy_json = $8, updated_at = NOW()
            WHERE id = $1
            "#,
        )
        .bind(route.id)
        .bind(&route.dest)
        .bind(format!("{:?}", route.dest_format))
        .bind(route.code.map(|c| c as i32))
        .bind(route.ttl.map(|t| t as i64))
        .bind(route.status.as_str())
        .bind(format!("{:?}", route.terminal))
        .bind(&policy_json)
        .execute(&mut *tx)
        .await
        .map_err(|e| ApiError::internal(e.to_string()))?;

        // Update properties
        let scripts_json = serde_json::to_string(&route.properties.scripts).unwrap_or_else(|_| "[]".to_string());
        let tags_json = serde_json::to_string(&route.properties.tags).unwrap_or_else(|_| "[]".to_string());
        let custom_json = serde_json::to_string(&route.properties.custom).unwrap_or_else(|_| "{}".to_string());
        let native_json = serde_json::to_string(&route.properties.native).unwrap_or_else(|_| "{}".to_string());
        let bundling_json = serde_json::to_string(&route.properties.bundling).unwrap_or_else(|_| "{}".to_string());
        let qr_settings_json = serde_json::to_string(&route.properties.qr_settings).unwrap_or_else(|_| "null".to_string());

        sqlx::query(
            r#"
            UPDATE route_properties
            SET workspace_id = $2, scripts_json = $3, tags_json = $4, custom_json = $5,
                native_json = $6, bundling_json = $7, qr_settings_json = $8,
                opengraph = $9, allow_debug = $10, conversion_opt_out = $11
            WHERE route_id = $1
            "#,
        )
        .bind(route.id)
        .bind(&route.properties.workspace_id)
        .bind(&scripts_json)
        .bind(&tags_json)
        .bind(&custom_json)
        .bind(&native_json)
        .bind(&bundling_json)
        .bind(&qr_settings_json)
        .bind(route.properties.opengraph)
        .bind(route.properties.allow_debug)
        .bind(route.properties.conversion_opt_out)
        .execute(&mut *tx)
        .await
        .map_err(|e| ApiError::internal(e.to_string()))?;
        route_coverage::refresh_route(&mut tx, route.id).await?;

        // Reconcile workspace_stats against whatever actually changed:
        // status flip, workspace reassignment, or both.
        if let Some(prior) = prior {
            let prior_switch: String = prior.try_get("switch").unwrap_or_default();
            let prior_is_active: bool = prior
                .try_get::<String, _>("status")
                .map(|s| s == "Active")
                .unwrap_or(true);
            let prior_workspace: Option<String> = prior.try_get("workspace_id").ok();
            let prior_workspace_id = Self::parse_workspace_id(&prior_workspace);

            if prior_switch == "main" {
                let new_workspace_id = Self::parse_workspace_id(&route.properties.workspace_id);
                let new_is_active = route.status.is_active();

                // Only touch stats when something that affects them actually
                // changed. A no-op edit (e.g. just `dest`) skips this
                // entirely; a status flip and/or workspace reassignment is
                // modeled as "remove the route's old contribution, add its
                // new one" - which collapses to a net-zero pair of updates
                // on the same row when the workspace didn't change.
                if prior_workspace_id != new_workspace_id || prior_is_active != new_is_active {
                    if let Some(old_ws) = prior_workspace_id {
                        Self::adjust_workspace_route_stats(&mut tx, old_ws, -1, prior_is_active)
                            .await?;
                    }
                    if let Some(new_ws) = new_workspace_id {
                        Self::adjust_workspace_route_stats(&mut tx, new_ws, 1, new_is_active)
                            .await?;
                    }
                }
            }
        }

        tx.commit().await.map_err(|e| ApiError::internal(e.to_string()))?;

        self.get_by_id(route.id)
            .await?
            .ok_or_else(|| ApiError::internal("Failed to retrieve updated route"))
    }

    async fn delete(&self, id: Uuid) -> Result<()> {
        let mut tx = self.pool.begin().await.map_err(|e| ApiError::internal(e.to_string()))?;

        let existing = sqlx::query(
            "SELECT r.switch, r.status, r.domain_id, p.workspace_id FROM routes r \
             LEFT JOIN route_properties p ON p.route_id = r.id WHERE r.id = $1 FOR UPDATE OF r",
        )
        .bind(id)
        .fetch_optional(&mut *tx)
        .await
        .map_err(|e| ApiError::internal(e.to_string()))?;

        // Delete properties first (foreign key)
        sqlx::query("DELETE FROM route_properties WHERE route_id = $1")
            .bind(id)
            .execute(&mut *tx)
            .await
            .map_err(|e| ApiError::internal(e.to_string()))?;

        sqlx::query("DELETE FROM routes WHERE id = $1")
            .bind(id)
            .execute(&mut *tx)
            .await
            .map_err(|e| ApiError::internal(e.to_string()))?;

        if let Some(existing) = existing {
            let switch: String = existing.try_get("switch").unwrap_or_default();
            if switch == "main" {
                let is_active: bool = existing
                    .try_get::<String, _>("status")
                    .map(|s| s == "Active")
                    .unwrap_or(true);
                let domain_id: Option<Uuid> = existing.try_get("domain_id").ok();
                let workspace_id: Option<String> = existing.try_get("workspace_id").ok();

                if let Some(domain_id) = domain_id {
                    Self::adjust_domain_stats(&mut tx, domain_id, -1).await?;
                }
                if let Some(workspace_id) = Self::parse_workspace_id(&workspace_id) {
                    Self::adjust_workspace_route_stats(&mut tx, workspace_id, -1, is_active).await?;
                }
            }
        }

        tx.commit().await.map_err(|e| ApiError::internal(e.to_string()))?;

        Ok(())
    }

    async fn pending_coverage(&self, after: Uuid, limit: i64) -> Result<Vec<Uuid>> {
        sqlx::query_scalar(
            "SELECT route_id FROM route_properties \
             WHERE track_conversions <> track_conversions_sent AND route_id > $1 \
             ORDER BY route_id LIMIT $2",
        )
        .bind(after)
        .bind(limit)
        .fetch_all(&self.pool)
        .await
        .map_err(|e| ApiError::internal(e.to_string()))
    }

    async fn mark_coverage_sent(&self, id: Uuid, sent: bool) -> Result<Option<bool>> {
        sqlx::query_scalar(
            "UPDATE route_properties SET track_conversions_sent = $2 WHERE route_id = $1 \
             RETURNING track_conversions",
        )
        .bind(id)
        .bind(sent)
        .fetch_optional(&self.pool)
        .await
        .map_err(|e| ApiError::internal(e.to_string()))
    }

    async fn bulk_create(&self, routes: &[Route]) -> Result<Vec<Route>> {
        let mut created = Vec::with_capacity(routes.len());
        for route in routes {
            created.push(self.create(route).await?);
        }
        Ok(created)
    }

    async fn bulk_update(&self, routes: &[Route]) -> Result<Vec<Route>> {
        let mut updated = Vec::with_capacity(routes.len());
        for route in routes {
            updated.push(self.update(route).await?);
        }
        Ok(updated)
    }

    async fn bulk_delete(&self, ids: &[Uuid]) -> Result<()> {
        for id in ids {
            self.delete(*id).await?;
        }
        Ok(())
    }

    async fn link_exists(&self, domain_id: Uuid, link: &str) -> Result<bool> {
        let row = sqlx::query(
            "SELECT EXISTS(SELECT 1 FROM routes WHERE domain_id = $1 AND link = $2 AND switch = 'main') as exists",
        )
        .bind(domain_id)
        .bind(link)
        .fetch_one(&self.pool)
        .await
        .map_err(|e| ApiError::internal(e.to_string()))?;

        Ok(row.try_get::<bool, _>("exists").unwrap_or(false))
    }

    async fn find_existing_links(&self, domain_id: Uuid, links: &[String]) -> Result<Vec<String>> {
        if links.is_empty() {
            return Ok(Vec::new());
        }

        let rows = sqlx::query(
            r#"
            SELECT link FROM routes
            WHERE domain_id = $1 AND link = ANY($2) AND switch = 'main'
            "#,
        )
        .bind(domain_id)
        .bind(links)
        .fetch_all(&self.pool)
        .await
        .map_err(|e| ApiError::internal(e.to_string()))?;

        Ok(rows
            .iter()
            .filter_map(|r| r.try_get::<String, _>("link").ok())
            .collect())
    }

    async fn count_by_domain(&self, domain_id: Uuid) -> Result<i64> {
        let row = sqlx::query(
            "SELECT COUNT(*) as count FROM routes WHERE domain_id = $1 AND switch = 'main'",
        )
        .bind(domain_id)
        .fetch_one(&self.pool)
        .await
        .map_err(|e| ApiError::internal(e.to_string()))?;

        Ok(row.try_get::<i64, _>("count").unwrap_or(0))
    }

    async fn get_by_owner(&self, owner_id: &str, limit: i32) -> Result<Vec<Route>> {
        let rows = sqlx::query(
            r#"
            SELECT r.*,
                   p.id as properties_id, p.route_id as prop_route_id, p.domain_id as prop_domain_id,
                   p.owner_id, p.creator_id, p.workspace_id,
                   p.scripts_json, p.tags_json, p.custom_json, p.native_json,
                   p.bundling_json, p.qr_settings_json, p.opengraph, p.allow_debug, p.conversion_opt_out, p.track_conversions
            FROM routes r
            LEFT JOIN route_properties p ON r.id = p.route_id
            WHERE p.owner_id = $1 AND r.switch = 'main'
            ORDER BY r.created_at DESC
            LIMIT $2
            "#,
        )
        .bind(owner_id)
        .bind(limit)
        .fetch_all(&self.pool)
        .await
        .map_err(|e| ApiError::internal(e.to_string()))?;

        Ok(rows.iter().filter_map(|r| Self::map_row(r).ok()).collect())
    }

    async fn count_by_workspace(&self, workspace_id: Uuid) -> Result<i64> {
        let row = sqlx::query(
            "SELECT COUNT(*) as count FROM routes r JOIN route_properties p ON r.id = p.route_id WHERE p.workspace_id = $1::text AND r.switch = 'main'",
        )
        .bind(workspace_id.to_string())
        .fetch_one(&self.pool)
        .await
        .map_err(|e| ApiError::internal(e.to_string()))?;

        Ok(row.try_get::<i64, _>("count").unwrap_or(0))
    }

    async fn list_blocked_by_workspace(&self, workspace_id: Uuid, limit: i32) -> Result<Vec<RouteInfo>> {
        let rows = sqlx::query(
            r#"
            SELECT r.id, r.link
            FROM routes r
            JOIN route_properties p ON p.route_id = r.id
            WHERE p.workspace_id = $1::text AND r.status = 'Blocked' AND r.switch = 'main'
            ORDER BY r.updated_at DESC
            LIMIT $2
            "#,
        )
        .bind(workspace_id.to_string())
        .bind(limit)
        .fetch_all(&self.pool)
        .await
        .map_err(|e| ApiError::internal(e.to_string()))?;

        Ok(rows
            .iter()
            .filter_map(|row| {
                let id: Uuid = row.try_get("id").ok()?;
                let link: String = row.try_get("link").ok()?;
                Some(RouteInfo { id, link, domain_name: None })
            })
            .collect())
    }
}
