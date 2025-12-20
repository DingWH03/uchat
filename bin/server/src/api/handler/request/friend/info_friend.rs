use axum::{Extension, extract::Query, response::IntoResponse};
use log::debug;

use crate::{api::handler::auth::auth_with_session, server::AppState};
use axum_extra::extract::TypedHeader;
use headers::Cookie;
use uchat_model::{
    Empty, UserDetailedInfo,
    request::{FriendRequest, RequestResponse},
};

/// 查看friend详细信息
#[utoipa::path(
    get,
    path = "/friend/info",
    params(
        FriendRequest
    ),
    responses(
        (status = 200, description = "获取个人信息", body = RequestResponse<UserDetailedInfo>),
        (status = 401, description = "认证失败", body = RequestResponse<Empty>)
    ),
    tag = "request/friend"
)]
pub async fn handle_info_friend(
    Extension(state): Extension<AppState>,
    TypedHeader(cookies): TypedHeader<Cookie>,
    Query(payload): Query<FriendRequest>,
) -> impl IntoResponse {
    debug!("处理查看好友信息请求: {:?}", payload);
    auth_with_session(&state, &cookies, move |req, _uid| async move {
        let req = req.lock().await;
        req.get_userinfo(payload.id).await
    })
    .await
}