use config::{Config, ConfigError, Environment, File};
use serde_derive::Deserialize;

/// The conversion stream.
#[derive(Debug, Deserialize, Clone)]
pub struct Stream {
    pub host: String,
    pub topic: String,
    /// Offsets are committed under this name.
    pub consumer: String,
}

#[derive(Debug, Deserialize, Clone)]
pub struct Clickhouse {
    pub url: String,
    pub database: String,
    pub user: Option<String>,
    pub password: Option<String>,
    /// Where click aggregation stores clicks. Read only.
    #[serde(default = "default_clicks_table")]
    pub clicks_table: String,
}

fn default_clicks_table() -> String {
    "click_stream".into()
}

#[derive(Debug, Deserialize, Clone)]
pub struct Intervals {
    /// How often waiting events are matched again.
    pub reconcile_millis: u64,
    /// How often late events, whose click was not found in time, are
    /// matched again.
    pub late_recheck_millis: u64,
}

#[derive(Debug, Deserialize, Clone)]
pub struct Settings {
    pub stream: Stream,
    pub clickhouse: Clickhouse,
    pub intervals: Intervals,
}

impl Settings {
    /// Reads `default`, then `{run_mode}` and `local` when present, then
    /// `APP__` environment variables, e.g. `APP__CLICKHOUSE__PASSWORD`.
    pub fn new(run_mode: &str, path: &str) -> Result<Self, ConfigError> {
        Config::builder()
            .add_source(File::with_name(&format!("{path}/default")))
            .add_source(File::with_name(&format!("{path}/{run_mode}")).required(false))
            .add_source(File::with_name(&format!("{path}/local")).required(false))
            .add_source(Environment::with_prefix("app").separator("__"))
            .build()?
            .try_deserialize()
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    const CONFIG: &str = concat!(env!("CARGO_MANIFEST_DIR"), "/config");

    #[test]
    fn reads_the_files_and_the_environment() {
        let settings = Settings::new("production", CONFIG).unwrap();
        assert_eq!(settings.stream.topic, "conversion-stream-main");
        assert_eq!(settings.stream.consumer, "conversions");
        assert_eq!(settings.clickhouse.clicks_table, "click_stream");
        assert_eq!(settings.intervals.reconcile_millis, 5_000);

        std::env::set_var("APP__CLICKHOUSE__PASSWORD", "from-env");
        let settings = Settings::new("production", CONFIG);
        std::env::remove_var("APP__CLICKHOUSE__PASSWORD");
        assert_eq!(settings.unwrap().clickhouse.password.as_deref(), Some("from-env"));
    }
}
