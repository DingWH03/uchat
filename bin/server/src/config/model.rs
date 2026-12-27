use serde::Deserialize;
use std::fmt;

#[derive(Debug, Deserialize, Clone)]
pub struct AppConfig {
    pub database: DatabaseConfig,
    pub redis: RedisConfig,
    pub server: ServerConfig,
    #[serde(default)]
    pub admin: AdminConfig,
    pub minio: MinioConfig,
    pub local: LocalStorageConfig,
    #[serde(default)]
    pub push: PushConfig,
}

fn default_admin_enabled() -> bool {
    true
}

fn default_admin_address() -> String {
    "127.0.0.1:25598".to_string()
}

#[derive(Debug, Deserialize, Clone)]
pub struct AdminConfig {
    #[serde(default = "default_admin_enabled")]
    pub enabled: bool,
    #[serde(default = "default_admin_address")]
    pub address: String,
}

impl Default for AdminConfig {
    fn default() -> Self {
        Self {
            enabled: default_admin_enabled(),
            address: default_admin_address(),
        }
    }
}

#[derive(Deserialize, Clone)]
pub struct DatabaseConfig {
    pub url: String,
    #[serde(rename = "type")]
    pub db_type: String,
}

impl fmt::Debug for DatabaseConfig {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.debug_struct("DatabaseConfig")
            .field("url", &"<redacted>")
            .field("db_type", &self.db_type)
            .finish()
    }
}

#[derive(Debug, Deserialize, Clone)]
pub struct RedisConfig {
    pub sessions: RedisInstance,
    pub events: RedisInstance,
    pub cache: RedisInstance,
}

#[derive(Deserialize, Clone)]
pub struct RedisInstance {
    pub url: String,
}

impl fmt::Debug for RedisInstance {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.debug_struct("RedisInstance")
            .field("url", &"<redacted>")
            .finish()
    }
}

fn default_session_expire_secs() -> i64 {
    7200
}

#[derive(Debug, Deserialize, Clone)]
pub struct ServerConfig {
    pub address: String,
    #[serde(default)]
    pub cookie_secure: bool,
    #[serde(default = "default_session_expire_secs")]
    pub session_expire_secs: i64,
}

#[derive(Deserialize, Clone)]
pub struct MinioConfig {
    pub endpoint: String,
    pub access_key: String,
    pub secret_key: String,
    pub bucket: String,
    pub base_url: String,
}

impl fmt::Debug for MinioConfig {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.debug_struct("MinioConfig")
            .field("endpoint", &"<redacted>")
            .field("access_key", &"<redacted>")
            .field("secret_key", &"<redacted>")
            .field("bucket", &self.bucket)
            .field("base_url", &"<redacted>")
            .finish()
    }
}

fn default_push_timeout_secs() -> u64 {
    5
}

#[derive(Debug, Deserialize, Clone)]
pub struct PushConfig {
    #[serde(default)]
    pub enabled: bool,
    #[serde(default)]
    pub endpoint: String,
    #[serde(default)]
    pub token: Option<String>,
    #[serde(default = "default_push_timeout_secs")]
    pub timeout_secs: u64,
}

impl Default for PushConfig {
    fn default() -> Self {
        Self {
            enabled: false,
            endpoint: String::new(),
            token: None,
            timeout_secs: default_push_timeout_secs(),
        }
    }
}

#[derive(Debug, Deserialize, Clone)]
pub struct LocalStorageConfig {
    pub storage_dir: String,
    #[serde(default)]
    pub enabled: bool,
}

#[cfg(test)]
mod tests {
    use super::AppConfig;

    fn example_config() -> AppConfig {
        config::Config::builder()
            .add_source(config::File::from_str(
                include_str!("../../../../config.toml.example"),
                config::FileFormat::Toml,
            ))
            .build()
            .expect("config.toml.example should build")
            .try_deserialize::<AppConfig>()
            .expect("config.toml.example should deserialize")
    }

    #[test]
    fn example_config_parses_and_matches_expected_shape() {
        let cfg = example_config();
        assert_eq!(cfg.server.address, "0.0.0.0:25597");
        assert!(!cfg.server.cookie_secure);
        assert_eq!(cfg.server.session_expire_secs, 7200);
        assert!(cfg.admin.enabled);
        assert_eq!(cfg.admin.address, "127.0.0.1:25598");
        assert_eq!(cfg.database.db_type, "postgres");
        assert!(cfg.database.url.contains("username:password"));
        assert_eq!(cfg.redis.sessions.url, "redis://:your_password@host:6379/0");
        assert_eq!(cfg.redis.events.url, "redis://:your_password@host:6379/1");
        assert_eq!(cfg.redis.cache.url, "redis://:your_password@host:6379/2");
        assert_eq!(cfg.minio.bucket, "uchat");
        assert!(!cfg.push.enabled);
        assert_eq!(cfg.push.timeout_secs, 5);
    }

    #[test]
    fn debug_output_redacts_secrets() {
        let cfg = example_config();
        let rendered = format!("{:?}", cfg);
        assert!(rendered.contains("<redacted>"));
        assert!(!rendered.contains("your_password"));
        assert!(!rendered.contains("your_minio_access_key"));
        assert!(!rendered.contains("your_minio_secret_key"));
        assert!(!rendered.contains("postgresql://"));
        assert!(!rendered.contains("http://minio-host"));
    }
}
