use axum::{Extension, Json, response::IntoResponse};
use axum_extra::extract::TypedHeader;
use headers::Cookie;
use uchat_model::request::FriendRequest;

use crate::{api::handler::auth::auth_with_session, server::AppState};

/// 获取收到的好友申请列表
#[utoipa::path(
    get,
    path = "/friend/requests",
    responses(
        (status = 200, description = "获取成功", body = uchat_model::request::RequestResponse<Vec<uchat_model::FriendRequestInfo>>),
        (status = 401, description = "认证失败", body = uchat_model::request::RequestResponse<uchat_model::Empty>)
    ),
    tag = "request/friend"
)]
pub async fn handle_get_friend_requests(
    Extension(state): Extension<AppState>,
    TypedHeader(cookies): TypedHeader<Cookie>,
) -> impl IntoResponse {
    auth_with_session(&state, &cookies, move |req, uid| async move {
        req.get_friend_requests(uid).await
    })
    .await
}

/// 获取好友申请完整概览（待处理收到/发出与历史记录）
#[utoipa::path(
    get,
    path = "/friend/requests/overview",
    responses(
        (status = 200, description = "获取成功", body = uchat_model::request::RequestResponse<uchat_model::FriendRequestOverview>),
        (status = 401, description = "认证失败", body = uchat_model::request::RequestResponse<uchat_model::Empty>)
    ),
    tag = "request/friend"
)]
pub async fn handle_get_friend_requests_overview(
    Extension(state): Extension<AppState>,
    TypedHeader(cookies): TypedHeader<Cookie>,
) -> impl IntoResponse {
    auth_with_session(&state, &cookies, move |req, uid| async move {
        req.get_friend_requests_overview(uid).await
    })
    .await
}

/// 同意好友申请
#[utoipa::path(
    post,
    path = "/friend/request/accept",
    request_body = FriendRequest,
    responses(
        (status = 200, description = "同意好友申请成功", body = uchat_model::request::RequestResponse<uchat_model::Empty>),
        (status = 400, description = "请求格式错误", body = uchat_model::request::RequestResponse<uchat_model::Empty>),
        (status = 401, description = "认证失败", body = uchat_model::request::RequestResponse<uchat_model::Empty>),
        (status = 404, description = "申请不存在", body = uchat_model::request::RequestResponse<uchat_model::Empty>)
    ),
    tag = "request/friend"
)]
pub async fn handle_accept_friend_request(
    Extension(state): Extension<AppState>,
    TypedHeader(cookies): TypedHeader<Cookie>,
    Json(payload): Json<FriendRequest>,
) -> impl IntoResponse {
    auth_with_session(&state, &cookies, move |req, uid| async move {
        req.accept_friend_request(uid, payload.id).await
    })
    .await
}

/// 拒绝好友申请
#[utoipa::path(
    post,
    path = "/friend/request/reject",
    request_body = FriendRequest,
    responses(
        (status = 200, description = "拒绝好友申请成功", body = uchat_model::request::RequestResponse<uchat_model::Empty>),
        (status = 400, description = "请求格式错误", body = uchat_model::request::RequestResponse<uchat_model::Empty>),
        (status = 401, description = "认证失败", body = uchat_model::request::RequestResponse<uchat_model::Empty>),
        (status = 404, description = "申请不存在", body = uchat_model::request::RequestResponse<uchat_model::Empty>)
    ),
    tag = "request/friend"
)]
pub async fn handle_reject_friend_request(
    Extension(state): Extension<AppState>,
    TypedHeader(cookies): TypedHeader<Cookie>,
    Json(payload): Json<FriendRequest>,
) -> impl IntoResponse {
    auth_with_session(&state, &cookies, move |req, uid| async move {
        req.reject_friend_request(uid, payload.id).await
    })
    .await
}

/// 删除好友
#[utoipa::path(
    post,
    path = "/friend/remove",
    request_body = FriendRequest,
    responses(
        (status = 200, description = "删除成功", body = uchat_model::request::RequestResponse<uchat_model::Empty>),
        (status = 400, description = "请求格式错误", body = uchat_model::request::RequestResponse<uchat_model::Empty>),
        (status = 401, description = "认证失败", body = uchat_model::request::RequestResponse<uchat_model::Empty>)
    ),
    tag = "request/friend"
)]
pub async fn handle_delete_friend(
    Extension(state): Extension<AppState>,
    TypedHeader(cookies): TypedHeader<Cookie>,
    Json(payload): Json<FriendRequest>,
) -> impl IntoResponse {
    auth_with_session(&state, &cookies, move |req, uid| async move {
        req.delete_friend(uid, payload.id).await
    })
    .await
}
