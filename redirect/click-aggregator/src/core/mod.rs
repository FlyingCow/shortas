use chrono::DateTime;
use chrono::Utc;

pub mod metrics;

use serde::Deserialize;
use serde::Serialize;


#[derive(Clone, Default, Debug, Serialize, Deserialize)]
pub struct TraceSpan {
    pub name: String,
    pub start_ms: f64,
    pub duration_ms: f64,
}

/// Debug trace data from click-router (only present when allow_debug=true)
#[derive(Clone, Default, Debug, Serialize, Deserialize)]
pub struct HitTrace {
    pub trace_id: String,
    pub spans: Vec<TraceSpan>,
    pub total_ms: f64,
    pub router_exit_utc: Option<DateTime<Utc>>,
}

#[derive(Clone, Default, Debug, Serialize, Deserialize)]
pub struct ClickStreamItem {
    pub id: String,
    pub owner_id: String,
    pub creator_id: String,
    pub route_id: String,
    pub workspace_id: String,
    pub created: DateTime<Utc>,
    pub dest: String,
    pub ip: String,
    pub continent: Option<String>,
    pub country: Option<String>,
    pub location: Option<String>,
    pub os_family: Option<String>,
    pub os_version: Option<String>,
    pub user_agent_family: Option<String>,
    pub user_agent_version: Option<String>,
    pub device_brand: Option<String>,
    pub device_family: Option<String>,
    pub device_model: Option<String>,
    pub session_first: Option<DateTime<Utc>>,
    pub session_clicks: Option<u128>,
    pub is_unique: bool,
    pub is_bot: bool,
    #[serde(default)]
    pub is_trackable: bool,
    /// Debug trace data from click-router (only present when allow_debug=true)
    #[serde(skip_serializing_if = "Option::is_none")]
    pub trace: Option<HitTrace>,
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn items_without_is_trackable_still_parse() {
        let mut item = serde_json::to_value(ClickStreamItem {
            is_trackable: true,
            ..Default::default()
        })
        .unwrap();
        assert!(serde_json::from_value::<ClickStreamItem>(item.clone()).unwrap().is_trackable);

        item.as_object_mut().unwrap().remove("is_trackable");
        assert!(!serde_json::from_value::<ClickStreamItem>(item).unwrap().is_trackable);
    }
}
