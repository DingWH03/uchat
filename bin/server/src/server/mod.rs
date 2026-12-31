// src/server.rs

mod route;

use crate::api::manager::Manager;
use crate::api::request::Request;
use crate::config::get_config;
use crate::db::factory::{DbType, create_database};
#[cfg(feature = "redis-support")]
use crate::redis::RedisClient;
use crate::session::SessionConfig;
use crate::session::create_session_manager;

use crate::cache::{CacheConfig, create_cache_manager};
use crate::event_bus::EventBus;
use crate::push::PushService;
use crate::storage::{StorageBackend, StorageConfig, init_storage};
use crate::utils::build_info::{BUILD_TIME, PKG_AUTHORS, PKG_NAME, VERSION, VERSION_CODE};
use axum::{
    Extension, Router,
    extract::{ConnectInfo, Request as AxumRequest},
    middleware::{self, Next},
    response::Response,
};
use log::{error, info};
use route::{admin_router, public_router};
use std::net::SocketAddr;
use std::sync::Arc;

#[derive(Clone)]
pub struct AppState {
    pub request: Arc<Request>,
    pub manager: Arc<Manager>,
}

pub struct Server {
    addr: SocketAddr,
    admin_addr: Option<SocketAddr>,
    app: Router,
    admin_app: Option<Router>,
}

/// 内部管理监听器仅由受信任的 `uchat-admin` 代理访问：
/// 用其写入的 `X-Forwarded-For` 还原真实客户端 IP 供登录限速/审计使用。
async fn trust_forwarded_ip(mut req: AxumRequest, next: Next) -> Response {
    if let Some(ip) = req
        .headers()
        .get("x-forwarded-for")
        .and_then(|value| value.to_str().ok())
        .and_then(|value| value.split(',').next())
        .and_then(|value| value.trim().parse::<std::net::IpAddr>().ok())
    {
        req.extensions_mut()
            .insert(ConnectInfo(SocketAddr::new(ip, 0)));
    }
    next.run(req).await
}

impl Server {
    pub async fn new(addr: SocketAddr) -> anyhow::Result<Self> {
        // 从全局配置文件中获取数据库连接字符串，完成初始化数据库操作
        let config = get_config();
        let database_url = config.database.url.clone();
        let db_type = match config.database.db_type.parse::<DbType>() {
            Ok(db_type) => db_type,
            Err(e) => {
                error!("未识别的数据库类型: {}", e);
                return Err(anyhow::anyhow!("未识别的数据库类型: {}", e));
            }
        };
        let db = create_database(db_type, &database_url).await.map_err(|e| {
            error!("数据库连接失败: {}", e);
            anyhow::anyhow!("数据库连接失败: {}", e)
        })?;

        // 初始化redis连接池
        #[cfg(feature = "session-redis")]
        let redis_client_session = {
            let redis_url = config.redis.sessions.url.clone();
            let redis_client = RedisClient::new(&redis_url).await;
            match redis_client {
                Err(e) => {
                    error!("[Session] Redis连接失败: {}", e);
                    return Err(anyhow::anyhow!("[Session] Redis连接失败: {}", e));
                }
                Ok(client) => {
                    info!("[Session] Redis连接成功");
                    Arc::new(client)
                }
            }
        };
        #[cfg(feature = "cache-redis")]
        let redis_client_cache = {
            let redis_url = config.redis.cache.url.clone();
            let redis_client = RedisClient::new(&redis_url).await;
            match redis_client {
                Err(e) => {
                    error!("[Cache] Redis连接失败: {}", e);
                    return Err(anyhow::anyhow!("[Cache] Redis连接失败: {}", e));
                }
                Ok(client) => {
                    info!("[Cache] Redis连接成功");
                    client
                }
            }
        };
        // 选择会话存储配置
        #[cfg(not(feature = "session-redis"))]
        let session_config = {
            SessionConfig {
                expire_secs: config.server.session_expire_secs.max(60),
            }
        };
        #[cfg(feature = "session-redis")]
        let session_config = {
            SessionConfig {
                redis: redis_client_session.clone(),
                session_expire_secs: config.server.session_expire_secs.max(60),
            }
        };
        let login_limiter: Arc<dyn crate::security::LoginRateLimitBackend> = {
            #[cfg(feature = "session-redis")]
            {
                Arc::new(crate::security::RedisLoginRateLimiter::new(
                    redis_client_session.clone(),
                ))
            }
            #[cfg(not(feature = "session-redis"))]
            {
                Arc::new(crate::security::MemoryLoginRateLimiter::default())
            }
        };
        // 选择缓存存储配置
        #[cfg(not(feature = "cache-redis"))]
        let cache_config = { CacheConfig {} };
        #[cfg(feature = "cache-redis")]
        let cache_config = {
            CacheConfig {
                redis: Arc::new(redis_client_cache),
                expire_secs: Some(7200), // 默认会话过期时间为2小时
            }
        };
        // 从环境变量读取 MinIO（或其他存储）配置
        let storage_config = StorageConfig {
            endpoint: config.minio.endpoint.clone(),
            access_key: config.minio.access_key.clone(),
            secret_key: config.minio.secret_key.clone(),
            bucket: config.minio.bucket.clone(),
            base_url: config.minio.base_url.clone(),
            local_dir: config.local.storage_dir.clone(), // 这个你可以选用默认
        };
        // 选用 MinIO 作为存储后端（以后可用环境变量或配置动态切换）
        let storage_backend = if config.local.enabled {
            StorageBackend::Local
        } else {
            StorageBackend::Minio
        };
        // 初始化存储
        let storage = init_storage(storage_backend, &storage_config)
            .await
            .map_err(|e| {
                error!("对象存储初始化失败: {}", e);
                anyhow::anyhow!("对象存储初始化失败: {}", e)
            })?;
        crate::archive::spawn_archive_task(db.clone(), config.archive.retention_days);
        crate::media_maintenance::spawn_media_cleanup(db.clone(), storage.clone());
        let sessions = create_session_manager(session_config).await;
        let cache = create_cache_manager(cache_config).await;
        let event_bus = if config.redis.events.url.is_empty() {
            EventBus::local()
        } else {
            match EventBus::from_url(&config.redis.events.url).await {
                Ok(bus) => bus,
                Err(e) => {
                    error!("事件广播总线连接失败: {}", e);
                    return Err(anyhow::anyhow!("事件广播总线连接失败: {}", e));
                }
            }
        };
        event_bus.spawn_subscriber(sessions.clone());
        let push = PushService::from_config(&config.push, db.clone()).map_err(|e| {
            error!("推送服务初始化失败: {}", e);
            anyhow::anyhow!("推送服务初始化失败: {}", e)
        })?;
        push.spawn_worker();
        let request = Arc::new(Request::new(
            db.clone(),
            sessions.clone(),
            storage.clone(),
            cache,
            event_bus,
            push,
            login_limiter,
        ));
        let manager = Arc::new(Manager::new(db, sessions));
        let state = AppState { request, manager };

        let admin_addr = if config.admin.enabled {
            let parsed = config.admin.address.parse::<SocketAddr>().map_err(|e| {
                error!("无效的管理 API 监听地址 {}: {}", config.admin.address, e);
                anyhow::anyhow!("无效的管理 API 监听地址")
            })?;
            if parsed == addr {
                error!("管理 API 监听地址不能与公网监听地址相同: {}", addr);
                return Err(anyhow::anyhow!("管理 API 监听地址不能与公网监听地址相同"));
            }
            Some(parsed)
        } else {
            info!("管理 API 内部监听已禁用");
            None
        };

        // 公网路由：不挂载 /manager/** 与管理面板
        #[allow(unused_mut)]
        let mut app = public_router().layer(Extension(state.clone()));

        // 条件编译：仅在启用 swagger 特性时添加
        #[cfg(feature = "swagger")]
        {
            use crate::api::doc;
            use utoipa_swagger_ui::SwaggerUi;
            app =
                app.merge(SwaggerUi::new("/swagger").url("/api-docs/openapi.json", doc::openapi()));
        }

        // 内部管理路由：仅挂载在独立管理监听地址上
        let admin_app = admin_addr.map(|_| {
            admin_router()
                .layer(Extension(state))
                .layer(middleware::from_fn(trust_forwarded_ip))
        });

        Ok(Server {
            addr,
            admin_addr,
            app,
            admin_app,
        })
    }

    pub async fn run(self) -> Result<(), Box<dyn std::error::Error>> {
        let Server {
            addr,
            admin_addr,
            app,
            admin_app,
        } = self;
        let banner = r#"
            _    _          _               _
            | |  | |        | |             | |
            | |  | |   ___  | |__     __ _  | |_
            | |  | |  / __| | '_ \   / _` | | __|
            | |__| | | (__  | | | | | (_| | | |_
             \____/   \___| |_| |_|  \__,_|  \__|

        "#;

        println!("{}", banner);
        println!("项目名称     : {}", PKG_NAME);
        println!("版本号       : {}", VERSION);
        println!("版本代号     : {}", VERSION_CODE);
        println!("作者         : {}", PKG_AUTHORS);
        println!("构建时间     : {}", BUILD_TIME);
        println!("公网监听地址 : http://{}", addr);
        match admin_addr {
            Some(admin_addr) => println!("管理 API 地址: http://{}（仅内部网络访问）", admin_addr),
            None => println!("管理 API 地址: 已禁用"),
        }
        let now = chrono::Local::now();
        println!("启动时间     : {}\n", now.format("%Y-%m-%d %H:%M:%S"));

        let listener = tokio::net::TcpListener::bind(addr).await?;
        let (shutdown_tx, shutdown_rx) = tokio::sync::watch::channel(false);
        tokio::spawn(async move {
            shutdown_signal().await;
            info!("收到关闭信号，开始优雅关闭");
            let _ = shutdown_tx.send(true);
        });
        match (admin_addr, admin_app) {
            (Some(admin_addr), Some(admin_app)) => {
                let admin_listener = tokio::net::TcpListener::bind(admin_addr).await?;
                let mut public_rx = shutdown_rx.clone();
                let public_service = async move {
                    axum::serve(
                        listener,
                        app.into_make_service_with_connect_info::<SocketAddr>(),
                    )
                    .with_graceful_shutdown(async move {
                        let _ = public_rx.wait_for(|v| *v).await;
                    })
                    .await
                };
                let mut admin_rx = shutdown_rx;
                let admin_service = async move {
                    axum::serve(
                        admin_listener,
                        admin_app.into_make_service_with_connect_info::<SocketAddr>(),
                    )
                    .with_graceful_shutdown(async move {
                        let _ = admin_rx.wait_for(|v| *v).await;
                    })
                    .await
                };
                tokio::try_join!(public_service, admin_service)?;
            }
            _ => {
                let mut rx = shutdown_rx;
                axum::serve(
                    listener,
                    app.into_make_service_with_connect_info::<SocketAddr>(),
                )
                .with_graceful_shutdown(async move {
                    let _ = rx.wait_for(|v| *v).await;
                })
                .await?;
            }
        }
        info!("服务已退出");
        Ok(())
    }
}

async fn shutdown_signal() {
    let ctrl_c = async {
        let _ = tokio::signal::ctrl_c().await;
    };
    #[cfg(unix)]
    let terminate = async {
        match tokio::signal::unix::signal(tokio::signal::unix::SignalKind::terminate()) {
            Ok(mut signal) => {
                signal.recv().await;
            }
            Err(_) => std::future::pending::<()>().await,
        }
    };
    #[cfg(not(unix))]
    let terminate = std::future::pending::<()>();
    tokio::select! {
        _ = ctrl_c => {},
        _ = terminate => {},
    }
}
