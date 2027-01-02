// server/route/mod.rs
mod authentication;
mod friend;
mod group;
mod manager;
mod message;
mod push;
mod user;

use crate::api::handler;
use crate::metrics::METRICS;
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
use uchat_model::{ManagerResponse, request::RequestResponse};

static REQUEST_ID: AtomicU64 = AtomicU64::new(1);

/// 贯穿单次请求的请求 ID（可由上游通过 `x-request-id` 传入）。
#[derive(Clone, Debug)]
pub struct RequestId(#[allow(dead_code)] pub String);

fn valid_request_id(value: &str) -> bool {
    !value.is_empty()
        && value.len() <= 128
        && value
            .chars()
            .all(|c| c.is_ascii_alphanumeric() || matches!(c, '-' | '_' | '.' | ':'))
}

async fn request_context(mut req: Request, next: Next) -> Response {
    let incoming = req
        .headers()
        .get("x-request-id")
        .and_then(|v| v.to_str().ok())
        .filter(|v| valid_request_id(v))
        .map(|v| v.to_string());
    let request_id =
        incoming.unwrap_or_else(|| REQUEST_ID.fetch_add(1, Ordering::Relaxed).to_string());
    req.extensions_mut().insert(RequestId(request_id.clone()));
    let method = req.method().clone();
    let path = req.uri().path().to_string();
    let start = Instant::now();
    METRICS.http_request_started();
    let mut response = next.run(req).await;
    let status = response.status().as_u16();
    let elapsed = start.elapsed();
    let elapsed_ms = elapsed.as_millis();
    METRICS.http_request_finished(status, elapsed.as_secs_f64());
    if let Ok(value) = HeaderValue::from_str(&request_id) {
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

/// 校验客户端版本/协议头；health/ready/meta/files 与文档路由不要求版本头。
fn client_version_guard_path_bypass(path: &str) -> bool {
    matches!(
        path,
        "/" | "/ping" | "/healthz" | "/readyz" | "/meta/version"
    ) || path == "/files"
        || path.starts_with("/files/")
        || path.starts_with("/swagger")
        || path.starts_with("/api-docs")
}

pub(crate) fn check_client_compat(
    client_version: Option<&str>,
    protocol_version: Option<&str>,
    min_client_version: &str,
) -> Result<(), String> {
    let current_protocol = uchat_model::frame::VERSION;
    let Some(client_version) = client_version.map(str::trim).filter(|v| !v.is_empty()) else {
        return Err("缺少客户端版本信息，请升级客户端".to_string());
    };
    let Some(protocol_version) = protocol_version.map(str::trim).filter(|v| !v.is_empty()) else {
        return Err("缺少客户端协议版本信息，请升级客户端".to_string());
    };
    let protocol: u8 = protocol_version
        .parse()
        .map_err(|_| "客户端协议版本非法，请升级客户端".to_string())?;
    if protocol != current_protocol {
        return Err(format!(
            "客户端协议版本 v{protocol} 不受支持（当前需要 v{current_protocol}），请升级客户端"
        ));
    }
    if !uchat_model::version::client_version_supported(client_version, min_client_version) {
        return Err(format!(
            "客户端版本 {client_version} 低于最低支持版本 {min_client_version}，请升级客户端"
        ));
    }
    Ok(())
}

async fn client_version_guard(req: Request, next: Next) -> Response {
    if client_version_guard_path_bypass(req.uri().path()) {
        return next.run(req).await;
    }
    let cfg = &crate::config::get_config().server;
    let client_version = req
        .headers()
        .get("x-uchat-client-version")
        .and_then(|v| v.to_str().ok());
    let protocol_version = req
        .headers()
        .get("x-uchat-protocol-version")
        .and_then(|v| v.to_str().ok());
    if let Err(message) =
        check_client_compat(client_version, protocol_version, &cfg.min_client_version)
    {
        info!(
            target: "request",
            "reject incompatible client path={} client_version={:?} protocol={:?} min_client={} reason={}",
            req.uri().path(),
            client_version,
            protocol_version,
            cfg.min_client_version,
            message
        );
        return RequestResponse::<uchat_model::VersionInfo>::upgrade_required(
            message,
            handler::current_version_info(),
        )
        .into_response();
    }
    next.run(req).await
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

const MAX_REQUEST_BODY_BYTES: usize = 27 * 1024 * 1024;

/// 公网 API：不包含管理后台与管理面板路由。
pub fn public_router() -> Router {
    Router::new()
        .route("/", get(handler::handle_request))
        .route("/ping", get(handler::ping))
        .route("/healthz", get(handler::handle_healthz))
        .route("/readyz", get(handler::handle_readyz))
        .route("/meta/version", get(handler::handle_version))
        .route("/files/{*path}", get(handler::handle_file))
        .nest("/auth", authentication::router())
        .nest("/friend", friend::router())
        .nest("/group", group::router())
        .nest("/message", message::router())
        .nest("/push", push::router())
        .nest("/user", user::router())
        .layer(DefaultBodyLimit::max(MAX_REQUEST_BODY_BYTES))
        .layer(middleware::from_fn(client_version_guard))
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
        .route("/metrics", get(handler::handle_metrics))
        .nest("/auth", authentication::router())
        .merge(protected)
        .layer(DefaultBodyLimit::max(MAX_REQUEST_BODY_BYTES))
        .layer(middleware::from_fn(request_context))
}

#[cfg(test)]
mod version_guard_tests {
    use super::check_client_compat;

    #[test]
    fn client_compat_accepts_current_headers() {
        let protocol = uchat_model::frame::VERSION.to_string();
        assert!(check_client_compat(Some("1.0.5"), Some(&protocol), "1.0.5").is_ok());
        assert!(check_client_compat(Some("1.2.0+7"), Some(&protocol), "1.0.5").is_ok());
    }

    #[test]
    fn client_compat_rejects_missing_or_old_or_wrong_protocol() {
        let protocol = uchat_model::frame::VERSION.to_string();
        assert!(check_client_compat(None, Some(&protocol), "1.0.5").is_err());
        assert!(check_client_compat(Some("1.0.5"), None, "1.0.5").is_err());
        assert!(check_client_compat(Some("1.0.4"), Some(&protocol), "1.0.5").is_err());
        let old_protocol = (uchat_model::frame::VERSION - 1).to_string();
        assert!(check_client_compat(Some("1.0.5"), Some(&old_protocol), "1.0.5").is_err());
    }
}
