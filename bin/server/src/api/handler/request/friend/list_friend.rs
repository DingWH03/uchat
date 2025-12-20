use axum::{Extension, response::IntoResponse};
use log::debug;

use crate::{api::handler::auth::auth_with_session, server::AppState};
use axum_extra::extract::TypedHeader;
use headers::Cookie;
use uchat_model::{Empty, UserSimpleInfo, UserSimpleInfoWithStatus, request::RequestResponse};

/// 获取好友列表
#[utoipa::path(
    get,
    path = "/friend/list",
    responses(
        (status = 200, description = "获取成功", body = RequestResponse<Vec<UserSimpleInfo>>),
        (status = 401, description = "认证失败", body = RequestResponse<Empty>),
        (status = 500, description = "服务器错误", body = RequestResponse<Empty>)
    ),
    tag = "request/friend"
)]
pub async fn handle_list_friend(
    Extension(state): Extension<AppState>,
    TypedHeader(cookies): TypedHeader<Cookie>,
) -> impl IntoResponse {
    debug!("处理获取好友列表请求");

    auth_with_session(&state, &cookies, move | req, uid | async move {
        let req = req.lock().await;
        req.get_friends(uid).await
    }).await
}

/// 获取好友列表(带状态信息)
#[utoipa::path(
    get,
    path = "/friend/listv2",
    responses(
        (status = 200, description = "获取成功", body = RequestResponse<Vec<UserSimpleInfoWithStatus>>),
        (status = 401, description = "认证失败", body = RequestResponse<Empty>),
        (status = 500, description = "服务器错误", body = RequestResponse<Empty>)
    ),
    tag = "request/friend"
)]
pub async fn handle_list_friend_with_status(
    Extension(state): Extension<AppState>,
    TypedHeader(cookies): TypedHeader<Cookie>,
) -> impl IntoResponse {
    debug!("处理获取好友列表请求");

    auth_with_session(&state, &cookies, move | req, uid | async move {
        let req = req.lock().await;
        req.get_friends_with_status(uid).await
    }).await
}
