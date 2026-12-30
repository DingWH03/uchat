use dotenv::dotenv;
use log::{error, info};
use std::net::SocketAddr;
use std::path::PathBuf;
use uchat_server::{api, config, server};

#[tokio::main]
async fn main() {
    if std::env::args().any(|arg| arg == "--print-openapi") {
        match serde_json::to_string_pretty(&api::doc::openapi()) {
            Ok(json) => {
                println!("{json}");
                return;
            }
            Err(e) => {
                eprintln!("生成 OpenAPI 失败: {e}");
                std::process::exit(1);
            }
        }
    }
    dotenv().ok();
    let config = match config::init_config() {
        Ok(config) => config,
        Err(e) => {
            eprintln!("加载配置出现错误：{e}");
            std::process::exit(1);
        }
    };
    init_logging(&config.log);
    info!(
        "配置加载成功：监听地址={}，数据库类型={}",
        config.server.address, config.database.db_type
    );

    let result = start().await;
    if let Err(e) = &result {
        error!("服务启动失败: {e}");
    }
    uchat_logging::shutdown();
    if result.is_err() {
        std::process::exit(1);
    }
}

fn init_logging(settings: &config::model::LoggingConfig) {
    let default_level = if cfg!(debug_assertions) {
        uchat_logging::LogLevel::Debug
    } else {
        uchat_logging::LogLevel::Info
    };
    let level = uchat_logging::LogLevel::parse(&settings.level).unwrap_or(default_level);
    let mut log_config = uchat_logging::LogConfig {
        app_name: "uchat-server".to_string(),
        dir: (!settings.dir.trim().is_empty()).then(|| PathBuf::from(settings.dir.trim())),
        level,
        console: settings.console,
        max_file_bytes: settings.max_file_bytes,
        max_files: settings.max_files,
        max_age_days: settings.max_age_days,
        queue_capacity: settings.queue_capacity,
    };
    log_config.apply_env_overrides();
    if let Err(e) = uchat_logging::init(log_config) {
        eprintln!("[log] 初始化失败: {e}");
    }
}

async fn start() -> Result<(), Box<dyn std::error::Error>> {
    // 从配置中获取服务端监听字符串
    let server_url = config::get_config().server.address.clone();
    let addr = server_url.parse::<SocketAddr>()?;

    let server = server::Server::new(addr).await?;

    server.run().await?;

    Ok(())
}
