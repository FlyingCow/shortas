//! Workspace invitation repository implementation using SQLx.

use async_trait::async_trait;
use chrono::{DateTime, Utc};
use sqlx::{PgPool, Row};
use uuid::Uuid;

use super::plan_limits;
use crate::domain::entities::{ApiError, InvitationStatus, Result, WorkspaceInvitation};
use crate::domain::traits::InvitationRepository;

/// PostgreSQL workspace invitation repository.
pub struct PgInvitationRepository {
    pool: PgPool,
}

impl PgInvitationRepository {
    /// `limit` is the workspace Owner's member limit, when enforced.
    async fn insert(&self, invitation: &WorkspaceInvitation, limit: Option<Option<u64>>) -> Result<WorkspaceInvitation> {
        let mut tx = self.pool.begin().await.map_err(|e| ApiError::internal(e.to_string()))?;
        if let Some(limit) = limit {
            plan_limits::guard_members(&mut tx, invitation.workspace_id, limit, None).await?;
        }
        sqlx::query(
            r#"
            INSERT INTO workspace_invitations
                (id, workspace_id, invited_email, invited_user_id, role, invited_by, token_hash, status, expires_at, created_at)
            VALUES ($1, $2, $3, $4, $5, $6, $7, $8, $9, $10)
            "#,
        )
        .bind(invitation.id)
        .bind(invitation.workspace_id)
        .bind(&invitation.invited_email)
        .bind(&invitation.invited_user_id)
        .bind(&invitation.role)
        .bind(&invitation.invited_by)
        .bind(&invitation.token_hash)
        .bind(invitation.status.as_str())
        .bind(invitation.expires_at)
        .bind(invitation.created_at)
        .execute(&mut *tx)
        .await
        .map_err(|e| {
            // SQLSTATE 23505 = unique_violation - closes the race between the
            // controller's "already a pending invite?" pre-check and this
            // insert, so a double-submit reads as a clean conflict, not a
            // raw constraint-violation message under a 500.
            if e.as_database_error().and_then(|db| db.code()).as_deref() == Some("23505") {
                ApiError::conflict("There is already a pending invitation for this email")
            } else {
                ApiError::internal(e.to_string())
            }
        })?;
        tx.commit().await.map_err(|e| ApiError::internal(e.to_string()))?;

        self.get_by_id(invitation.id)
            .await?
            .ok_or_else(|| ApiError::internal("Failed to retrieve created invitation"))
    }

    pub fn new(pool: PgPool) -> Self {
        Self { pool }
    }

    fn map_row(row: &sqlx::postgres::PgRow) -> Result<WorkspaceInvitation> {
        let id: Uuid = row.try_get("id").map_err(|e| ApiError::internal(e.to_string()))?;
        let workspace_id: Uuid = row.try_get("workspace_id").map_err(|e| ApiError::internal(e.to_string()))?;
        let invited_email: String = row.try_get("invited_email").unwrap_or_default();
        let invited_user_id: Option<String> = row.try_get("invited_user_id").ok();
        let role: String = row.try_get("role").unwrap_or_else(|_| "Member".to_string());
        let invited_by: String = row.try_get("invited_by").unwrap_or_default();
        let token_hash: String = row.try_get("token_hash").unwrap_or_default();
        let status_str: String = row.try_get("status").unwrap_or_else(|_| "Pending".to_string());
        let expires_at: DateTime<Utc> = row.try_get("expires_at").unwrap_or_else(|_| Utc::now());
        let created_at: DateTime<Utc> = row.try_get("created_at").unwrap_or_else(|_| Utc::now());
        let responded_at: Option<DateTime<Utc>> = row.try_get("responded_at").ok();

        Ok(WorkspaceInvitation {
            id,
            workspace_id,
            invited_email,
            invited_user_id,
            role,
            invited_by,
            token_hash,
            status: InvitationStatus::from_str(&status_str),
            expires_at,
            created_at,
            responded_at,
        })
    }

    async fn set_status(&self, id: Uuid, status: InvitationStatus) -> Result<()> {
        sqlx::query(
            "UPDATE workspace_invitations SET status = $2, responded_at = NOW() WHERE id = $1",
        )
        .bind(id)
        .bind(status.as_str())
        .execute(&self.pool)
        .await
        .map_err(|e| ApiError::internal(e.to_string()))?;

        Ok(())
    }
}

#[async_trait]
impl InvitationRepository for PgInvitationRepository {
    async fn create(&self, invitation: &WorkspaceInvitation) -> Result<WorkspaceInvitation> {
        self.insert(invitation, None).await
    }

    async fn create_limited(&self, invitation: &WorkspaceInvitation, limit: Option<u64>) -> Result<WorkspaceInvitation> {
        self.insert(invitation, Some(limit)).await
    }

    async fn get_by_id(&self, id: Uuid) -> Result<Option<WorkspaceInvitation>> {
        let row = sqlx::query("SELECT * FROM workspace_invitations WHERE id = $1")
            .bind(id)
            .fetch_optional(&self.pool)
            .await
            .map_err(|e| ApiError::internal(e.to_string()))?;

        match row {
            Some(r) => Ok(Some(Self::map_row(&r)?)),
            None => Ok(None),
        }
    }

    async fn get_by_token_hash(&self, token_hash: &str) -> Result<Option<WorkspaceInvitation>> {
        let row = sqlx::query("SELECT * FROM workspace_invitations WHERE token_hash = $1")
            .bind(token_hash)
            .fetch_optional(&self.pool)
            .await
            .map_err(|e| ApiError::internal(e.to_string()))?;

        match row {
            Some(r) => Ok(Some(Self::map_row(&r)?)),
            None => Ok(None),
        }
    }

    async fn get_pending_for_email(
        &self,
        workspace_id: Uuid,
        email: &str,
    ) -> Result<Option<WorkspaceInvitation>> {
        let row = sqlx::query(
            r#"
            SELECT * FROM workspace_invitations
            WHERE workspace_id = $1 AND LOWER(invited_email) = LOWER($2) AND status = 'Pending'
            "#,
        )
        .bind(workspace_id)
        .bind(email)
        .fetch_optional(&self.pool)
        .await
        .map_err(|e| ApiError::internal(e.to_string()))?;

        match row {
            Some(r) => Ok(Some(Self::map_row(&r)?)),
            None => Ok(None),
        }
    }

    async fn list_pending_by_workspace(&self, workspace_id: Uuid) -> Result<Vec<WorkspaceInvitation>> {
        let rows = sqlx::query(
            "SELECT * FROM workspace_invitations WHERE workspace_id = $1 AND status = 'Pending' ORDER BY created_at DESC",
        )
        .bind(workspace_id)
        .fetch_all(&self.pool)
        .await
        .map_err(|e| ApiError::internal(e.to_string()))?;

        Ok(rows.iter().filter_map(|r| Self::map_row(r).ok()).collect())
    }

    async fn mark_accepted(&self, id: Uuid) -> Result<()> {
        self.set_status(id, InvitationStatus::Accepted).await
    }

    async fn mark_declined(&self, id: Uuid) -> Result<()> {
        self.set_status(id, InvitationStatus::Declined).await
    }

    async fn mark_revoked(&self, id: Uuid) -> Result<()> {
        self.set_status(id, InvitationStatus::Revoked).await
    }

    async fn expire_overdue(&self) -> Result<i64> {
        let result = sqlx::query(
            "UPDATE workspace_invitations SET status = 'Expired' WHERE status = 'Pending' AND expires_at <= NOW()",
        )
        .execute(&self.pool)
        .await
        .map_err(|e| ApiError::internal(e.to_string()))?;

        Ok(result.rows_affected() as i64)
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::domain::entities::{ErrorCode, UserWorkspace, Workspace};
    use crate::domain::traits::WorkspaceRepository;
    use crate::infrastructure::repositories::conversion_repo::tests::test_pool;
    use crate::infrastructure::repositories::plan_repo::tests::insert_user;
    use crate::infrastructure::repositories::PgWorkspaceRepository;

    fn invite(workspace: Uuid, email: &str) -> WorkspaceInvitation {
        WorkspaceInvitation::new(workspace, email.into(), None, "Member".into(), "owner".into(), Uuid::new_v4().to_string())
    }

    #[tokio::test]
    #[ignore = "needs PostgreSQL"]
    async fn pending_invitations_count_toward_member_limit() {
        let pool = test_pool().await;
        let (invitations, workspaces) = (PgInvitationRepository::new(pool.clone()), PgWorkspaceRepository::new(pool.clone()));
        let owner = Uuid::new_v4().to_string();
        let ws = workspaces.create_owned(&Workspace::new("w".into(), "User".into()), &owner, None).await.unwrap();
        let member = insert_user(&pool).await;

        // Owner's limit is 2: one member plus one pending invitation fill it.
        workspaces.add_member_limited(&UserWorkspace::new(member, ws.id, "Member".into()), Some(2), None).await.unwrap();
        invitations.create_limited(&invite(ws.id, "a@x.test"), Some(2)).await.unwrap();
        let err = invitations.create_limited(&invite(ws.id, "b@x.test"), Some(2)).await.unwrap_err();
        assert_eq!(err.code, ErrorCode::UpgradeRequired);
        assert_eq!(err.entitlement.unwrap().usage, Some(2));
    }

    #[tokio::test]
    #[ignore = "needs PostgreSQL"]
    async fn accepting_over_a_reduced_limit_is_refused_and_stays_pending() {
        let pool = test_pool().await;
        let (invitations, workspaces) = (PgInvitationRepository::new(pool.clone()), PgWorkspaceRepository::new(pool.clone()));
        let owner = Uuid::new_v4().to_string();
        let ws = workspaces.create_owned(&Workspace::new("w".into(), "User".into()), &owner, None).await.unwrap();
        let invited = insert_user(&pool).await;
        let invitation = invitations.create_limited(&invite(ws.id, "c@x.test"), Some(1)).await.unwrap();

        // At a limit of 1 the invitation itself is the only usage: accepting fits.
        let membership = UserWorkspace::new(invited.clone(), ws.id, "Member".into());
        let err = workspaces.add_member_limited(&membership, Some(0), Some(invitation.id)).await.unwrap_err();
        assert_eq!(err.code, ErrorCode::UpgradeRequired, "limit reduced to 0");
        let still = invitations.get_by_id(invitation.id).await.unwrap().unwrap();
        assert_eq!(still.status, InvitationStatus::Pending);
        workspaces.add_member_limited(&membership, Some(1), Some(invitation.id)).await.unwrap();
    }
}
