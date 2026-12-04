//! Application settings and configuration.

use config::{Config, ConfigError, Environment, File};
use serde::Deserialize;

const DEV_RUN_MODE: &str = "development";

/// Root settings structure. Every section is `#[serde(default)]` so a
/// binary that only needs a subset (e.g. `notification-worker` doesn't
/// care about `server`/`jwt`/`click_router`/`elasticsearch`) can ship a
/// config file containing only the sections it actually reads.
#[derive(Debug, Clone, Deserialize)]
pub struct Settings {
    #[serde(default)]
    pub server: ServerSettings,
    #[serde(default)]
    pub database: DatabaseSettings,
    #[serde(default)]
    pub jwt: JwtSettings,
    #[serde(default)]
    pub click_router: ClickRouterSettings,
    #[serde(default)]
    pub route_verifier: RouteVerifierSettings,
    #[serde(default)]
    pub domain_verifier: DomainVerifierSettings,
    #[serde(default)]
    pub click_aggregator: ClickAggregatorSettings,
    #[serde(default)]
    pub elasticsearch: ElasticsearchSettings,
    #[serde(default)]
    pub minio: MinioSettings,
    #[serde(default)]
    pub rabbitmq: RabbitMqSettings,
    #[serde(default)]
    pub shared_domains: SharedDomainsSettings,
    #[serde(default)]
    pub email: EmailSettings,
    #[serde(default)]
    pub mcp: McpSettings,
}

/// Remote MCP server (`/mcp`) settings.
#[derive(Debug, Clone, Deserialize)]
#[serde(default)]
pub struct McpSettings {
    /// Serve `/mcp` and the protected-resource metadata. Off unless enabled.
    pub enabled: bool,
    /// Public URL of the MCP endpoint, advertised as the protected resource
    /// (e.g. `https://api.example.com/mcp`). Required when enabled.
    pub resource_url: String,
    /// `Host` header values `/mcp` accepts (DNS-rebinding protection). Empty
    /// means just the host of `resource_url`.
    pub allowed_hosts: Vec<String>,
    /// Scopes advertised as `scopes_supported`; omitted when empty.
    pub scopes: Vec<String>,
}

impl Default for McpSettings {
    fn default() -> Self {
        Self {
            enabled: false,
            resource_url: String::new(),
            allowed_hosts: Vec::new(),
            scopes: Vec::new(),
        }
    }
}

impl McpSettings {
    /// The hosts `/mcp` accepts: the configured list, or else the host of
    /// `resource_url`.
    pub fn effective_allowed_hosts(&self) -> Vec<String> {
        if !self.allowed_hosts.is_empty() {
            return self.allowed_hosts.clone();
        }
        url::Url::parse(&self.resource_url)
            .ok()
            .and_then(|u| u.host_str().map(|h| h.trim_start_matches('[').trim_end_matches(']').to_string()))
            .into_iter()
            .collect()
    }
}

/// Shared domains settings.
#[derive(Debug, Clone, Deserialize)]
pub struct SharedDomainsSettings {
    pub names: Vec<String>,
}

impl Default for SharedDomainsSettings {
    fn default() -> Self {
        Self {
            names: vec!["shortas.space".to_string()],
        }
    }
}

/// HTTP server settings.
#[derive(Debug, Clone, Deserialize)]
pub struct ServerSettings {
    pub host: String,
    pub port: u16,
}

impl Default for ServerSettings {
    fn default() -> Self {
        Self {
            host: "0.0.0.0".to_string(),
            port: 8080,
        }
    }
}

/// PostgreSQL database settings.
#[derive(Debug, Clone, Deserialize)]
pub struct DatabaseSettings {
    pub host: String,
    pub port: u16,
    pub username: String,
    pub password: String,
    pub database: String,
    pub max_connections: u32,
}

impl DatabaseSettings {
    /// Get the connection string.
    pub fn connection_string(&self) -> String {
        format!(
            "postgres://{}:{}@{}:{}/{}",
            self.username, self.password, self.host, self.port, self.database
        )
    }
}

impl Default for DatabaseSettings {
    fn default() -> Self {
        Self {
            host: "localhost".to_string(),
            port: 5432,
            username: "postgres".to_string(),
            password: "postgres".to_string(),
            database: "shortas".to_string(),
            max_connections: 10,
        }
    }
}

/// JWT authentication settings.
#[derive(Debug, Clone, Deserialize)]
pub struct JwtSettings {
    pub issuer: String,
    pub audience: String,
    pub jwks_url: String,
}

impl Default for JwtSettings {
    fn default() -> Self {
        Self {
            issuer: "https://auth.shortas.work/realms/shortas".to_string(),
            audience: "shortas-api".to_string(),
            jwks_url: "https://auth.shortas.work/realms/shortas/protocol/openid-connect/certs".to_string(),
        }
    }
}

/// Click Router API settings.
#[derive(Debug, Clone, Deserialize)]
pub struct ClickRouterSettings {
    pub base_url: String,
    pub timeout_ms: u64,
}

impl Default for ClickRouterSettings {
    fn default() -> Self {
        Self {
            base_url: "http://localhost:8081".to_string(),
            timeout_ms: 5000,
        }
    }
}

/// Route Verifier API settings (registers routes for ongoing Safe Browsing checks).
#[derive(Debug, Clone, Deserialize)]
pub struct RouteVerifierSettings {
    pub base_url: String,
    pub timeout_ms: u64,
}

impl Default for RouteVerifierSettings {
    fn default() -> Self {
        Self {
            base_url: "http://localhost:5831".to_string(),
            timeout_ms: 5000,
        }
    }
}

/// Domain Verifier API settings (registers domains for ongoing DNS verification).
#[derive(Debug, Clone, Deserialize)]
pub struct DomainVerifierSettings {
    pub base_url: String,
    pub timeout_ms: u64,
    /// Key for the TXT challenge value of custom domains. Required, and must
    /// stay the same across deployments: changing it changes the value for
    /// every domain added afterwards.
    #[serde(default)]
    pub txt_secret: String,
}

impl Default for DomainVerifierSettings {
    fn default() -> Self {
        Self {
            base_url: "http://localhost:5830".to_string(),
            timeout_ms: 5000,
            txt_secret: String::new(),
        }
    }
}

/// Click Aggregator API settings.
#[derive(Debug, Clone, Deserialize)]
pub struct ClickAggregatorSettings {
    pub base_url: String,
    pub timeout_ms: u64,
}

impl Default for ClickAggregatorSettings {
    fn default() -> Self {
        Self {
            base_url: "http://localhost:8082".to_string(),
            timeout_ms: 10000,
        }
    }
}

/// Elasticsearch settings.
#[derive(Debug, Clone, Deserialize)]
pub struct ElasticsearchSettings {
    pub url: String,
    pub routes_index: String,
}

impl Default for ElasticsearchSettings {
    fn default() -> Self {
        Self {
            url: "http://localhost:9200".to_string(),
            routes_index: "routes".to_string(),
        }
    }
}

/// MinIO/S3 settings.
#[derive(Debug, Clone, Deserialize)]
pub struct MinioSettings {
    /// Custom S3 endpoint (MinIO/LocalStack). Leave unset for real AWS S3.
    pub endpoint: Option<String>,
    /// Public endpoint for presigned URLs (browser-accessible). Falls back to endpoint if not set.
    pub public_endpoint: Option<String>,
    pub region: String,
    /// Static credentials (MinIO/LocalStack). Leave unset to use the ECS task's IAM role.
    pub access_key: Option<String>,
    pub secret_key: Option<String>,
    pub bucket: String,
}

impl Default for MinioSettings {
    fn default() -> Self {
        Self {
            endpoint: None,
            public_endpoint: None,
            region: "us-east-1".to_string(),
            access_key: None,
            secret_key: None,
            bucket: "shortas".to_string(),
        }
    }
}

/// RabbitMQ settings.
#[derive(Debug, Clone, Deserialize)]
pub struct RabbitMqSettings {
    pub url: String,
    pub domain_verification_queue: String,
    pub route_status_queue: String,
    /// Fanout exchange domain-verifier publishes `DomainStateChangedMessage` to.
    /// The consumer's queue must be bound to this exchange or messages are dropped.
    #[serde(default = "default_domain_state_exchange")]
    pub domain_state_exchange: String,
    /// Fanout exchange route-verifier publishes `RouteStatusChangedMessage` to.
    /// The consumer's queue must be bound to this exchange or messages are dropped.
    #[serde(default = "default_route_status_exchange")]
    pub route_status_exchange: String,
    #[serde(default = "default_notifications_exchange")]
    pub notifications_exchange: String,
    #[serde(default = "default_notifications_queue")]
    pub notifications_queue: String,
    #[serde(default = "default_notifications_retry_queue")]
    pub notifications_retry_queue: String,
    #[serde(default = "default_notifications_dead_queue")]
    pub notifications_dead_queue: String,
    /// Retry delay, enforced by the retry queue's message TTL.
    #[serde(default = "default_notifications_retry_delay_ms")]
    pub notifications_retry_delay_ms: u32,
    /// Redeliveries (via `x-death` count) before a message is routed to the dead queue.
    #[serde(default = "default_notifications_max_retries")]
    pub notifications_max_retries: i64,
}

fn default_domain_state_exchange() -> String {
    "domain.state.changed".to_string()
}

fn default_route_status_exchange() -> String {
    "route.status.changed".to_string()
}

fn default_notifications_exchange() -> String {
    "notifications".to_string()
}

fn default_notifications_queue() -> String {
    "notifications".to_string()
}

fn default_notifications_retry_queue() -> String {
    "notifications.retry".to_string()
}

fn default_notifications_dead_queue() -> String {
    "notifications.dead".to_string()
}

fn default_notifications_retry_delay_ms() -> u32 {
    30_000
}

fn default_notifications_max_retries() -> i64 {
    5
}

/// Email sending settings. "smtp" talks to a local relay (MailHog in dev);
/// "ses" uses AWS SES via the ECS task's IAM role.
#[derive(Debug, Clone, Deserialize)]
pub struct EmailSettings {
    #[serde(default = "default_email_provider")]
    pub provider: String,
    #[serde(default)]
    pub smtp_host: String,
    #[serde(default)]
    pub smtp_port: u16,
    #[serde(default)]
    pub ses_region: String,
    #[serde(default = "default_from_address")]
    pub from_address: String,
    #[serde(default = "default_dashboard_base_url")]
    pub dashboard_base_url: String,
}

fn default_email_provider() -> String {
    // Prod-safe default: real deployments use SES via the ECS task's IAM role.
    // Local dev overrides this to "smtp" (MailHog) in development.toml.
    "ses".to_string()
}

fn default_from_address() -> String {
    "no-reply@shortas.space".to_string()
}

fn default_dashboard_base_url() -> String {
    "http://localhost:3000".to_string()
}

impl Default for EmailSettings {
    fn default() -> Self {
        Self {
            provider: default_email_provider(),
            smtp_host: "localhost".to_string(),
            smtp_port: 1025,
            ses_region: "us-east-1".to_string(),
            from_address: default_from_address(),
            dashboard_base_url: default_dashboard_base_url(),
        }
    }
}

impl Default for RabbitMqSettings {
    fn default() -> Self {
        Self {
            url: "amqp://localhost:5672".to_string(),
            domain_verification_queue: "domain-verification".to_string(),
            route_status_queue: "route-status".to_string(),
            domain_state_exchange: default_domain_state_exchange(),
            route_status_exchange: default_route_status_exchange(),
            notifications_exchange: default_notifications_exchange(),
            notifications_queue: default_notifications_queue(),
            notifications_retry_queue: default_notifications_retry_queue(),
            notifications_dead_queue: default_notifications_dead_queue(),
            notifications_retry_delay_ms: default_notifications_retry_delay_ms(),
            notifications_max_retries: default_notifications_max_retries(),
        }
    }
}

impl Settings {
    /// Load settings from config files and environment variables.
    ///
    /// Config files are loaded in the following order (later sources override earlier ones):
    /// 1. `{config_path}/default.toml` - Base configuration
    /// 2. `{config_path}/{run_mode}.toml` - Environment-specific config (optional)
    /// 3. `{config_path}/local.toml` - Local overrides, not in git (optional)
    /// 4. Environment variables with `APP__` prefix (e.g., `APP__SERVER__PORT=8080`)
    pub fn new(run_mode: Option<&str>, config_path: Option<&str>) -> Result<Self, ConfigError> {
        let run_mode = run_mode.unwrap_or(DEV_RUN_MODE);
        let path = config_path.unwrap_or("./config");

        let s = Config::builder()
            // Start off by merging in the "default" configuration file
            .add_source(File::with_name(&format!("{}/default", path)))
            // Add in the current environment file
            // Default to 'development' env
            // Note that this file is _optional_
            .add_source(File::with_name(&format!("{}/{}", path, run_mode)).required(false))
            // Add in a local configuration file
            // This file shouldn't be checked in to git
            .add_source(File::with_name(&format!("{}/local", path)).required(false))
            // Add in settings from the environment (with a prefix of APP)
            // Eg.. `APP__SERVER__PORT=8080 ./target/app` would set the `server.port` key
            .add_source(Environment::with_prefix("APP").separator("__"))
            .build()?;

        let settings: Self = s.try_deserialize()?;
        settings.validate()?;
        Ok(settings)
    }

    /// Reject settings the service cannot run with.
    pub fn validate(&self) -> Result<(), ConfigError> {
        if self.mcp.enabled {
            let ok = url::Url::parse(&self.mcp.resource_url)
                .is_ok_and(|u| matches!(u.scheme(), "http" | "https") && u.host_str().is_some());
            if !ok {
                return Err(ConfigError::Message(
                    "mcp.resource_url must be the public http(s) URL of /mcp when mcp.enabled (set APP__MCP__RESOURCE_URL)".into(),
                ));
            }
        }
        if self.domain_verifier.txt_secret.trim().is_empty() {
            return Err(ConfigError::Message(
                "domain_verifier.txt_secret is required (set APP__DOMAIN_VERIFIER__TXT_SECRET)".into(),
            ));
        }
        Ok(())
    }

    /// Load settings with default run mode and config path.
    /// Convenience method for backwards compatibility.
    pub fn load() -> anyhow::Result<Self> {
        Self::new(None, None).map_err(|e| anyhow::anyhow!("Failed to load settings: {}", e))
    }
}

impl Default for Settings {
    fn default() -> Self {
        Self {
            server: ServerSettings::default(),
            database: DatabaseSettings::default(),
            jwt: JwtSettings::default(),
            click_router: ClickRouterSettings::default(),
            route_verifier: RouteVerifierSettings::default(),
            domain_verifier: DomainVerifierSettings::default(),
            click_aggregator: ClickAggregatorSettings::default(),
            elasticsearch: ElasticsearchSettings::default(),
            minio: MinioSettings::default(),
            rabbitmq: RabbitMqSettings::default(),
            shared_domains: SharedDomainsSettings::default(),
            email: EmailSettings::default(),
            mcp: McpSettings::default(),
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn mcp_is_off_by_default() {
        assert!(!Settings::default().mcp.enabled);
    }

    #[test]
    fn enabled_mcp_needs_a_resource_url() {
        let mut settings = Settings::default();
        settings.domain_verifier.txt_secret = "x".into();
        settings.validate().unwrap();
        settings.mcp.enabled = true;
        assert!(settings.validate().unwrap_err().to_string().contains("resource_url"));
        settings.mcp.resource_url = "https://api.example.com/mcp".into();
        settings.validate().unwrap();
    }

    #[test]
    fn mcp_allowed_hosts_default_to_the_resource_host() {
        let mut mcp = McpSettings { resource_url: "https://api.example.com/mcp".into(), ..Default::default() };
        assert_eq!(mcp.effective_allowed_hosts(), vec!["api.example.com".to_string()]);
        mcp.resource_url = "http://localhost:8090/mcp".into();
        assert_eq!(mcp.effective_allowed_hosts(), vec!["localhost".to_string()]);
        mcp.allowed_hosts = vec!["a.example".into(), "b.example:8443".into()];
        assert_eq!(mcp.effective_allowed_hosts(), vec!["a.example".to_string(), "b.example:8443".to_string()]);
    }

    #[test]
    fn validate_rejects_empty_txt_secret() {
        let settings = Settings::default();
        let err = settings.validate().unwrap_err();
        assert!(err.to_string().contains("txt_secret"));
    }

    #[test]
    fn validate_rejects_blank_txt_secret() {
        let mut settings = Settings::default();
        settings.domain_verifier.txt_secret = "   ".into();
        assert!(settings.validate().is_err());
    }

    #[test]
    fn validate_accepts_txt_secret() {
        let mut settings = Settings::default();
        settings.domain_verifier.txt_secret = "secret".into();
        assert!(settings.validate().is_ok());
    }

    #[test]
    fn development_config_has_txt_secret() {
        let path = concat!(env!("CARGO_MANIFEST_DIR"), "/config");
        let settings = Settings::new(Some("development"), Some(path)).expect("development config loads");
        assert!(!settings.domain_verifier.txt_secret.is_empty());
    }
}
