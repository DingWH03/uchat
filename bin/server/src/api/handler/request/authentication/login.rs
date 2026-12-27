use std::net::SocketAddr;

use axum::{
    Extension, Json,
    extract::ConnectInfo,
    http::{HeaderValue, StatusCode, header},
    response::IntoResponse,
};
use log::debug;
use uchat_model::{
    Empty,
    request::{LoginRequest, RequestResponse},
};

use crate::server::AppState;

/// 登陆处理函数
#[utoipa::path(
    post,
    path = "/auth/login",
    request_body = LoginRequest,
    responses(
        (status = 200, description = "登陆成功", body = RequestResponse<String>),
        (status = 401, description = "认证失败", body = RequestResponse<Empty>),
        (status = 500, description = "服务器内部错误", body = RequestResponse<Empty>),
    ),
    tag = "request/auth"
)]
pub async fn handle_login(
    ConnectInfo(addr): ConnectInfo<SocketAddr>,
    Extension(state): Extension<AppState>,
    Json(payload): Json<LoginRequest>,
) -> impl IntoResponse {
    debug!("处理登录请求: {:?} 来自 IP: {}", payload, addr.ip());

    let mut request = state.request.lock().await;
    let resp = request
        .login(payload.userid, &payload.password, addr.ip())
        .await;

    // 后续鉴权都依赖 Cookie `session_id`；登录成功时必须写入 Set-Cookie
    if resp.status {
        if let Some(session_id) = resp.data.as_ref() {
            let cookie = format!(
                "session_id={}; Path=/; HttpOnly; SameSite=Lax",
                session_id
            );
            match HeaderValue::from_str(&cookie) {
                Ok(value) => {
                    return (
                        StatusCode::OK,
                        [(header::SET_COOKIE, value)],
                        Json(resp),
                    )
                        .into_response();
                }
                Err(e) => {
                    log::error!("构造 session Cookie 失败: {}", e);
                }
            }
        }
    }

    resp.into_response()
}
