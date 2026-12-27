// server/route/mod.rs
mod authentication;
mod friend;
mod group;
mod manager;
mod message;
mod user;

use crate::api::handler;
use axum::{Router, routing::get};

pub fn router() -> Router {
    Router::new()
        .route("/", get(handler::handle_request))
        .route("/ping", get(handler::ping))
        .route("/admin", get(crate::admin_panel::index))
        .route("/admin/", get(crate::admin_panel::index))
        .route("/admin/app.js", get(crate::admin_panel::app_js))
        .route("/admin/style.css", get(crate::admin_panel::style_css))
        .nest("/auth", authentication::router())
        .nest("/friend", friend::router())
        .nest("/group", group::router())
        .nest("/message", message::router())
        .nest("/manager", manager::router())
        // 兼容带尾斜杠的管理后台访问路径；权限校验由 handler 统一执行。
        .route(
            "/manager/",
            get(handler::manager::dashboard::handle_admin_dashboard),
        )
        .nest("/user", user::router())
}
