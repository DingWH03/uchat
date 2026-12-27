// server/route/mod.rs
mod authentication;
mod friend;
mod group;
mod manager;
mod message;
mod push;
mod user;

use crate::api::handler;
use crate::server::AppState;
use axum::{
    Extension, Router,
    extract::{DefaultBodyLimit, Request},
    http::{HeaderName, HeaderValue},
    middleware::{self, Next},
    response::{IntoResponse, Response},
    routing::get,
};
use log::info;
use std::sync::atomic::{AtomicU64, Ordering};
use std::time::Instant;
use uchat_model::ManagerResponse;

static REQUEST_ID: AtomicU64 = AtomicU64::new(1);

async fn request_context(req: Request, next: Next) -> Response {
    let request_id = REQUEST_ID.fetch_add(1, Ordering::Relaxed);
    let method = req.method().clone();
    let path = req.uri().path().to_string();
    let start = Instant::now();
    let mut response = next.run(req).await;
    let status = response.status().as_u16();
    let elapsed_ms = start.elapsed().as_millis();
    if let Ok(value) = HeaderValue::from_str(&request_id.to_string()) {
        response
            .headers_mut()
            .insert(HeaderName::from_static("x-request-id"), value);
    }
    info!(
        target: "request",
        "request_id={} method={} path={} status={} latency_ms={}",
        request_id, method, path, status, elapsed_ms
    );
    response
}

async fn require_admin(
    Extension(state): Extension<AppState>,
    req: Request,
    next: Next,
) -> Response {
    let jar = axum_extra::extract::CookieJar::from_headers(req.headers());
    let Some(cookie) = jar.get("session_id") else {
        return ManagerResponse::<()>::unauthorized().into_response();
    };
    let session_id = cookie.value().to_string();
    match state.manager.check_session_role(&session_id).await {
        Some(role) if role.is_admin() => {}
        Some(_) => return ManagerResponse::<()>::forbidden().into_response(),
        None => return ManagerResponse::<()>::unauthorized().into_response(),
    }
    let method = req.method().clone();
    let path = req.uri().path().to_string();
    let start = Instant::now();
    let response = next.run(req).await;
    info!(
        target: "audit",
        "admin_action method={} path={} status={} latency_ms={} session_fp={}",
        method,
        path,
        response.status().as_u16(),
        start.elapsed().as_millis(),
        crate::utils::session_fingerprint(&session_id)
    );
    response
}

const MAX_REQUEST_BODY_BYTES: usize = 24 * 1024 * 1024;

/// 公网 API：不包含管理后台与管理面板路由。
pub fn public_router() -> Router {
    Router::new()
        .route("/", get(handler::handle_request))
        .route("/ping", get(handler::ping))
        .route("/healthz", get(handler::handle_healthz))
        .route("/readyz", get(handler::handle_readyz))
        .route("/files/{*path}", get(handler::handle_file))
        .nest("/auth", authentication::router())
        .nest("/friend", friend::router())
        .nest("/group", group::router())
        .nest("/message", message::router())
        .nest("/push", push::router())
        .nest("/user", user::router())
        .layer(DefaultBodyLimit::max(MAX_REQUEST_BODY_BYTES))
        .layer(middleware::from_fn(request_context))
}

/// 内部管理 API：仅由主服务的内部管理监听器挂载，供独立 `uchat-admin` 服务代理访问。
pub fn admin_router() -> Router {
    let protected = Router::new()
        .nest("/manager", manager::router())
        // 兼容带尾斜杠的管理后台访问路径。
        .route(
            "/manager/",
            get(handler::manager::dashboard::handle_admin_dashboard),
        )
        .route_layer(middleware::from_fn(require_admin));

    Router::new()
        .route("/ping", get(handler::ping))
        .route("/healthz", get(handler::handle_healthz))
        .route("/readyz", get(handler::handle_readyz))
        .nest("/auth", authentication::router())
        .merge(protected)
        .layer(DefaultBodyLimit::max(MAX_REQUEST_BODY_BYTES))
        .layer(middleware::from_fn(request_context))
}
