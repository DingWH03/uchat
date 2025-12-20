use axum::{Extension, Json, response::IntoResponse};
use log::debug;

use crate::{api::handler::auth::auth_with_session, server::AppState};
use axum_extra::extract::TypedHeader;
use headers::Cookie;
use uchat_model::{
    Empty,
    request::{FriendRequest, RequestResponse},
};

/// 添加好友
#[utoipa::path(
    post,
    path = "/friend/add",
    request_body = FriendRequest,
    responses(
        (status = 200, description = "添加成功", body = RequestResponse<Empty>),
        (status = 401, description = "认证失败", body = RequestResponse<Empty>),
        (status = 400, description = "目标用户不存在", body = RequestResponse<Empty>)
    ),
    tag = "request/friend"
)]

pub async fn handle_add_friend(
    Extension(state): Extension<AppState>,
    TypedHeader(cookies): TypedHeader<Cookie>,
    Json(payload): Json<FriendRequest>,
) -> impl IntoResponse {
    debug!("处理添加好友请求: {:?}", payload);

    auth_with_session(&state, &cookies, move |req, uid| async move {
        let req = req.lock().await;
        req.add_friend(uid, payload.id).await
    })
    .await
}