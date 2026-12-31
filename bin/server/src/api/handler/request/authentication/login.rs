use std::net::SocketAddr;

use axum::{
    Extension, Json,
    extract::ConnectInfo,
    http::{StatusCode, header},
    response::IntoResponse,
};
use axum_extra::extract::TypedHeader;
use headers::UserAgent;
use log::debug;
use uchat_model::{
    Empty,
    request::{LoginRequest, RequestResponse},
};

use super::cookie::{session_cookie_header, to_header_value};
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
    user_agent: Option<TypedHeader<UserAgent>>,
    Json(payload): Json<LoginRequest>,
) -> impl IntoResponse {
    debug!(
        "处理登录请求: userid={} 来自 IP: {}",
        payload.userid,
        addr.ip()
    );

    let device = user_agent
        .map(|TypedHeader(ua)| ua.to_string())
        .map(|ua| {
            ua.chars()
                .filter(|c| !c.is_control())
                .take(200)
                .collect::<String>()
        })
        .filter(|ua| !ua.trim().is_empty());
    let request = state.request.clone();
    let resp = request
        .login(payload.userid, &payload.password, addr.ip(), device)
        .await;

    // 后续鉴权都依赖 Cookie `session_id`；登录成功时必须写入 Set-Cookie
    if resp.status
        && let Some(session_id) = resp.data.as_ref()
    {
        let cfg = crate::config::get_config();
        let cookie = session_cookie_header(
            session_id,
            cfg.server.session_expire_secs,
            cfg.server.cookie_secure,
        );
        match to_header_value(&cookie) {
            Some(value) => {
                return (StatusCode::OK, [(header::SET_COOKIE, value)], Json(resp)).into_response();
            }
            None => {
                log::error!("构造 session Cookie 失败");
            }
        }
    }

    resp.into_response()
}
