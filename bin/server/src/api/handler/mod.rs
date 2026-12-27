pub mod manager;
pub mod request;
pub mod ws;
mod auth;

use crate::server::AppState;
use axum::Extension;
use axum::response::IntoResponse;
use log::debug;
use uchat_model::{Empty, request::RequestResponse};
use axum::{extract::Path, http::StatusCode, response::Response};

#[utoipa::path(
    get,
    path = "/",
    tag = "测试接口",
    responses(
        (status = 200, description = "成功响应", body = String)
    )
)]

pub async fn handle_request() -> &'static str {
    "Hello, world!"
}

#[utoipa::path(
    get,
    path = "/ping",
    tag = "测试接口",
    responses(
        (status = 200, description = "成功响应", body = RequestResponse<Empty>)
    )
)]
pub async fn ping(Extension(state): Extension<AppState>) -> impl IntoResponse {
    // 接受http发出的ping请求
    // 测试request接口与客户端之间通信
    debug!("响应ping请求");
    let request = state.request.clone();
    request.ping().await.into_response()
}

pub async fn handle_healthz() -> impl IntoResponse {
    let resp = crate::api::request::Request::liveness();
    (StatusCode::OK, axum::Json(resp))
}

pub async fn handle_readyz(Extension(state): Extension<AppState>) -> impl IntoResponse {
    let (ok, details) = state.request.readiness().await;
    let status = if ok {
        StatusCode::OK
    } else {
        StatusCode::SERVICE_UNAVAILABLE
    };
    (status, axum::Json(details))
}

pub async fn handle_file(
    Extension(state): Extension<AppState>,
    Path(path): Path<String>,
) -> Response {
    match state.request.read_stored_file(&path).await {
        Ok(bytes) => {
            let content_type = match path.rsplit('.').next().unwrap_or("") {
                "png" => "image/png",
                "jpg" | "jpeg" => "image/jpeg",
                "webp" => "image/webp",
                "gif" => "image/gif",
                "mp4" => "video/mp4",
                "webm" => "video/webm",
                "mp3" => "audio/mpeg",
                "wav" => "audio/wav",
                "pdf" => "application/pdf",
                _ => "application/octet-stream",
            };
            ([(axum::http::header::CONTENT_TYPE, content_type)], bytes).into_response()
        }
        Err(_) => StatusCode::NOT_FOUND.into_response(),
    }
}
