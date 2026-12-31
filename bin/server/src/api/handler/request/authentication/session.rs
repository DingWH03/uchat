use axum::{Extension, Json, response::IntoResponse};
use log::debug;

use crate::server::AppState;
use axum_extra::extract::TypedHeader;
use headers::Cookie;
use uchat_model::{
    Empty, ManagerResponse, RoleType, UserSessionInfo,
    request::{RequestResponse, SessionRevokeRequest},
};

/// 会话有效性检查接口
///
/// 检查客户端当前 Cookie 中的 `session_id` 是否有效，并返回用户的身份角色。
/// 通常用于客户端启动后自动判断是否已登录或会话是否过期。
///
/// ### 用法示例
/// - 请求方式：`GET /check_session`
/// - 请求头中需携带 Cookie：`session_id=...`
/// - 返回：
///   - `status: true` 表示登录状态有效
///   - `data`: 用户的角色（如 User、Admin、Invalid）
///
/// 若未携带 Cookie 或会话已失效，将返回 `status: false` 和 `data: null`。
#[utoipa::path(
    get,
    path = "/auth/check_session",
    responses(
        (status = 200, description = "会话有效", body = RequestResponse<RoleType>),
        (status = 401, description = "会话无效", body = RequestResponse<Empty>)
    ),
    tag = "request/auth"
)]
pub async fn handle_check_session(
    Extension(state): Extension<AppState>,
    TypedHeader(cookies): TypedHeader<Cookie>,
) -> impl IntoResponse {
    debug!("检查会话是否有效");

    let session_id = if let Some(session_id_cookie) = cookies.get("session_id") {
        session_id_cookie.to_string()
    } else {
        return ManagerResponse::<()>::unauthorized().into_response();
    };

    let request_lock = state.request.clone();
    // 通过会话id获取用户id
    request_lock
        .check_session_role(&session_id)
        .await
        .into_response()
}

/// 列出当前用户登录设备/会话
#[utoipa::path(
    get,
    path = "/auth/sessions",
    responses(
        (status = 200, description = "获取成功", body = RequestResponse<Vec<UserSessionInfo>>),
        (status = 401, description = "认证失败", body = RequestResponse<Empty>)
    ),
    tag = "request/auth"
)]
pub async fn handle_list_sessions(
    Extension(state): Extension<AppState>,
    TypedHeader(cookies): TypedHeader<Cookie>,
) -> impl IntoResponse {
    let Some(session_id) = cookies.get("session_id") else {
        return RequestResponse::<Vec<UserSessionInfo>>::unauthorized().into_response();
    };
    let req = state.request.clone();
    let Some(uid) = req.check_session(session_id).await else {
        return RequestResponse::<Vec<UserSessionInfo>>::unauthorized().into_response();
    };
    req.list_user_sessions(uid, session_id)
        .await
        .into_response()
}

/// 下线指定其他设备会话
#[utoipa::path(
    post,
    path = "/auth/sessions/revoke",
    request_body = SessionRevokeRequest,
    responses(
        (status = 200, description = "已下线", body = RequestResponse<Empty>),
        (status = 401, description = "认证失败", body = RequestResponse<Empty>)
    ),
    tag = "request/auth"
)]
pub async fn handle_revoke_session(
    Extension(state): Extension<AppState>,
    TypedHeader(cookies): TypedHeader<Cookie>,
    Json(payload): Json<SessionRevokeRequest>,
) -> impl IntoResponse {
    let Some(session_id) = cookies.get("session_id") else {
        return RequestResponse::<()>::unauthorized().into_response();
    };
    let req = state.request.clone();
    let Some(uid) = req.check_session(session_id).await else {
        return RequestResponse::<()>::unauthorized().into_response();
    };
    req.revoke_user_session(uid, session_id, &payload.session_key)
        .await
        .into_response()
}
