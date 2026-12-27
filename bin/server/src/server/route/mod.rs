// server/route/mod.rs
mod authentication;
mod friend;
mod group;
mod manager;
mod message;
mod user;

use crate::api::handler;
use axum::{
    Router,
    extract::DefaultBodyLimit,
    routing::get,
};

const MAX_REQUEST_BODY_BYTES: usize = 4 * 1024 * 1024;

/// 公网 API：不包含管理后台与管理面板路由。
pub fn public_router() -> Router {
    Router::new()
        .route("/", get(handler::handle_request))
        .route("/ping", get(handler::ping))
        .nest("/auth", authentication::router())
        .nest("/friend", friend::router())
        .nest("/group", group::router())
        .nest("/message", message::router())
        .nest("/user", user::router())
        .layer(DefaultBodyLimit::max(MAX_REQUEST_BODY_BYTES))
}

/// 内部管理 API：仅由主服务的内部管理监听器挂载，供独立 `uchat-admin` 服务代理访问。
pub fn admin_router() -> Router {
    Router::new()
        .route("/ping", get(handler::ping))
        .nest("/auth", authentication::router())
        .nest("/manager", manager::router())
        // 兼容带尾斜杠的管理后台访问路径；权限校验由 handler 统一执行。
        .route(
            "/manager/",
            get(handler::manager::dashboard::handle_admin_dashboard),
        )
        .layer(DefaultBodyLimit::max(MAX_REQUEST_BODY_BYTES))
}
