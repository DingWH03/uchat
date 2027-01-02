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
    #[serde(default)]
    pub log: LoggingConfig,
    #[serde(default)]
    pub archive: ArchiveConfig,
}

fn default_retention_days() -> u64 {
    0
}

#[derive(Debug, Deserialize, Clone, Default)]
pub struct ArchiveConfig {
    /// 消息保留天数；0 表示不自动归档（默认）。
    #[serde(default = "default_retention_days")]
    pub retention_days: u64,
}

fn default_log_dir() -> String {
    "logs".to_string()
}

fn default_log_console() -> bool {
    true
}

fn default_log_max_file_bytes() -> u64 {
    5 * 1024 * 1024
}

fn default_log_max_files() -> usize {
    5
}

fn default_log_max_age_days() -> u64 {
    7
}

fn default_log_queue_capacity() -> usize {
    2048
}

#[derive(Debug, Deserialize, Clone)]
pub struct LoggingConfig {
    /// 日志级别 error/warn/info/debug/trace；留空时 debug 构建默认 debug，release 默认 info。
    #[serde(default)]
    pub level: String,
    /// 日志目录；留空表示仅输出到控制台。
    #[serde(default = "default_log_dir")]
    pub dir: String,
    /// 是否同时镜像到 stderr。
    #[serde(default = "default_log_console")]
    pub console: bool,
    #[serde(default = "default_log_max_file_bytes")]
    pub max_file_bytes: u64,
    #[serde(default = "default_log_max_files")]
    pub max_files: usize,
    #[serde(default = "default_log_max_age_days")]
    pub max_age_days: u64,
    #[serde(default = "default_log_queue_capacity")]
    pub queue_capacity: usize,
}

impl Default for LoggingConfig {
    fn default() -> Self {
        Self {
            level: String::new(),
            dir: default_log_dir(),
            console: default_log_console(),
            max_file_bytes: default_log_max_file_bytes(),
            max_files: default_log_max_files(),
            max_age_days: default_log_max_age_days(),
            queue_capacity: default_log_queue_capacity(),
        }
    }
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
    /// 最低支持的客户端版本；低于此版本或协议不匹配时返回 426。
    #[serde(default = "default_min_client_version")]
    pub min_client_version: String,
    /// 客户端升级提示地址。
    #[serde(default = "default_upgrade_url")]
    pub upgrade_url: String,
}

fn default_min_client_version() -> String {
    uchat_model::version::RELEASE_VERSION.to_string()
}

fn default_upgrade_url() -> String {
    uchat_model::version::UPGRADE_URL.to_string()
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

fn default_push_provider() -> String {
    "webhook".to_string()
}

#[derive(Deserialize, Clone)]
pub struct PushConfig {
    #[serde(default)]
    pub enabled: bool,
    /// 推送提供方：webhook（通用 Webhook 网关）或 jpush（极光统一推送）
    #[serde(default = "default_push_provider")]
    pub provider: String,
    #[serde(default)]
    pub endpoint: String,
    #[serde(default)]
    pub token: Option<String>,
    #[serde(default = "default_push_timeout_secs")]
    pub timeout_secs: u64,
    #[serde(default)]
    pub jpush_app_key: String,
    #[serde(default)]
    pub jpush_master_secret: String,
    #[serde(default)]
    pub apns_production: bool,
}

impl Default for PushConfig {
    fn default() -> Self {
        Self {
            enabled: false,
            provider: default_push_provider(),
            endpoint: String::new(),
            token: None,
            timeout_secs: default_push_timeout_secs(),
            jpush_app_key: String::new(),
            jpush_master_secret: String::new(),
            apns_production: false,
        }
    }
}

impl fmt::Debug for PushConfig {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        let redacted = |value: &str| {
            if value.is_empty() {
                "<empty>"
            } else {
                "<redacted>"
            }
        };
        f.debug_struct("PushConfig")
            .field("enabled", &self.enabled)
            .field("provider", &self.provider)
            .field("endpoint", &self.endpoint)
            .field(
                "token",
                &self.token.as_deref().map(redacted).unwrap_or("<none>"),
            )
            .field("timeout_secs", &self.timeout_secs)
            .field("jpush_app_key", &redacted(&self.jpush_app_key))
            .field("jpush_master_secret", &redacted(&self.jpush_master_secret))
            .field("apns_production", &self.apns_production)
            .finish()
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
        assert_eq!(cfg.server.min_client_version, "1.0.5");
        assert_eq!(
            cfg.server.upgrade_url,
            "https://github.com/DingWH03/uchat/releases/latest"
        );
        assert!(cfg.admin.enabled);
        assert_eq!(cfg.admin.address, "127.0.0.1:25598");
        assert_eq!(cfg.database.db_type, "postgres");
        assert!(cfg.database.url.contains("username:password"));
        assert_eq!(cfg.redis.sessions.url, "redis://:your_password@host:6379/0");
        assert_eq!(cfg.redis.events.url, "redis://:your_password@host:6379/1");
        assert_eq!(cfg.redis.cache.url, "redis://:your_password@host:6379/2");
        assert_eq!(cfg.minio.bucket, "uchat");
        assert!(!cfg.push.enabled);
        assert_eq!(cfg.push.provider, "webhook");
        assert_eq!(cfg.push.timeout_secs, 5);
        assert!(!cfg.push.apns_production);
        assert_eq!(cfg.log.dir, "logs");
        assert!(cfg.log.console);
        assert_eq!(cfg.log.max_files, 5);
        assert_eq!(cfg.log.max_age_days, 7);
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

        let mut push = cfg.push.clone();
        push.token = Some("super-secret-token".to_string());
        push.jpush_app_key = "jpush-key".to_string();
        push.jpush_master_secret = "jpush-master-secret".to_string();
        let rendered = format!("{:?}", push);
        assert!(!rendered.contains("super-secret-token"));
        assert!(!rendered.contains("jpush-key"));
        assert!(!rendered.contains("jpush-master-secret"));
        assert!(rendered.contains("<redacted>"));
    }
}
