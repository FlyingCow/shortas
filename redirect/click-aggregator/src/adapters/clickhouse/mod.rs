use std::time::Duration;

use anyhow::{Context, Result};
use chrono::{DateTime, Utc};
use clickhouse::{Client, Row};
use serde::{Deserialize, Serialize};
use settings::ClickStreamStoreConfig;

use crate::core::ClickStreamItem;

pub mod settings;

/// Longest an INSERT may take before it is abandoned and tried again.
const INSERT_TIMEOUT: Duration = Duration::from_secs(30);

/// Writes clicks to ClickHouse, one INSERT per batch. Each INSERT is ended
/// before returning, so none is left open for ClickHouse to abandon.
#[derive(Clone)]
pub struct ClickhouseClickStreamStore {
    client: Client,
    table: String,
}

#[derive(Clone, Default, Debug, Serialize, Deserialize)]
pub struct ClickStreamItemRow {
    pub id: String,
    pub owner_id: String,
    pub creator_id: String,
    pub route_id: String,
    pub workspace_id: String,
    #[serde(with = "clickhouse::serde::chrono::datetime64::millis")]
    pub created: DateTime<Utc>,
    pub dest: String,
    pub ip: String,
    // Geographic fields - non-nullable with default "_unknown"
    pub continent: String,
    pub country: String,
    pub location: String,
    // OS fields - non-nullable with default "_unknown"
    pub os_family: String,
    pub os_version: String,
    // User agent fields - non-nullable with default "_unknown"
    pub user_agent_family: String,
    pub user_agent_version: String,
    // Device fields - non-nullable with default "_unknown"
    pub device_brand: String,
    pub device_family: String,
    pub device_model: String,
    // Session fields - non-nullable with defaults
    #[serde(with = "clickhouse::serde::chrono::datetime64::millis")]
    pub session_first: DateTime<Utc>,
    pub session_clicks: u64,
    pub is_unique: u8,
    pub is_bot: u8,
    pub is_trackable: u8,
}

impl Row for ClickStreamItemRow {
    const COLUMN_NAMES: &'static [&'static str] = &[
        "id",
        "owner_id",
        "creator_id",
        "route_id",
        "workspace_id",
        "created",
        "dest",
        "ip",
        "continent",
        "country",
        "location",
        "os_family",
        "os_version",
        "user_agent_family",
        "user_agent_version",
        "device_brand",
        "device_family",
        "device_model",
        "session_first",
        "session_clicks",
        "is_unique",
        "is_bot",
        "is_trackable",
    ];
}

impl ClickhouseClickStreamStore {
    pub fn new(settings: &ClickStreamStoreConfig) -> Self {
        let mut client = Client::default()
            .with_url(&settings.url)
            .with_database(&settings.database);
        if let Some(user) = &settings.user {
            client = client.with_user(user);
        }
        if let Some(password) = &settings.password {
            client = client.with_password(password);
        }
        Self {
            client,
            table: settings.table.clone(),
        }
    }

    /// Stores `rows` in one INSERT. If this fails, none or all of them may be
    /// stored.
    pub async fn insert(&self, rows: &[ClickStreamItemRow]) -> Result<()> {
        if rows.is_empty() {
            return Ok(());
        }
        tokio::time::timeout(INSERT_TIMEOUT, async {
            let mut insert = self.client.insert::<ClickStreamItemRow>(&self.table)?;
            for row in rows {
                insert.write(row).await?;
            }
            insert.end().await
        })
        .await
        .context("the insert timed out")?
        .context("the insert failed")
    }
}

/// The row of a click, or `None` when a required field is empty.
pub fn row(click: ClickStreamItem) -> Option<ClickStreamItemRow> {
    const UNKNOWN: &str = "_unknown";
    let unknown = |value: Option<String>| value.unwrap_or_else(|| UNKNOWN.to_string());
    let required = [
        &click.id, &click.owner_id, &click.creator_id, &click.route_id,
        &click.workspace_id, &click.dest, &click.ip,
    ];
    if required.iter().any(|field| field.is_empty()) {
        tracing::warn!(
            id = %click.id, owner_id = %click.owner_id, creator_id = %click.creator_id,
            route_id = %click.route_id, workspace_id = %click.workspace_id,
            dest = %click.dest, ip = %click.ip,
            "Skipping a click with missing required fields"
        );
        return None;
    }
    let epoch = DateTime::from_timestamp(0, 0).unwrap();
    Some(ClickStreamItemRow {
        id: click.id,
        owner_id: click.owner_id,
        creator_id: click.creator_id,
        route_id: click.route_id,
        workspace_id: click.workspace_id,
        created: click.created,
        dest: click.dest,
        ip: click.ip,
        continent: unknown(click.continent),
        country: unknown(click.country),
        location: unknown(click.location),
        os_family: unknown(click.os_family),
        os_version: unknown(click.os_version),
        user_agent_family: unknown(click.user_agent_family),
        user_agent_version: unknown(click.user_agent_version),
        device_brand: unknown(click.device_brand),
        device_family: unknown(click.device_family),
        device_model: unknown(click.device_model),
        session_first: click.session_first.unwrap_or(epoch),
        session_clicks: click.session_clicks.unwrap_or(0) as u64,
        is_unique: click.is_unique.into(),
        is_bot: click.is_bot.into(),
        is_trackable: click.is_trackable.into(),
    })
}
