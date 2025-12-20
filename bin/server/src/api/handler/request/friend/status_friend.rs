use axum::{Extension, Json, response::IntoResponse};
use log::debug;

use crate::{api::handler::auth::auth_with_session, server::AppState};
use axum_extra::extract::TypedHeader;
use headers::Cookie;
use uchat_model::{
    Empty, UserStatus,
    request::{CheckStatusRequest, RequestResponse},
};

/// 使用好友id批量查询好友在线情况
#[utoipa::path(
    post,
    path = "/friend/status",
    request_body = CheckStatusRequest,
    responses(
        (status = 200, description = "获取成功", body = RequestResponse<Vec<UserStatus>>),
        (status = 401, description = "认证失败", body = RequestResponse<Empty>),
        (status = 500, description = "服务器错误", body = RequestResponse<Empty>)
    ),
    tag = "request/friend"
)]
pub async fn handle_get_status_by_userid(
    Extension(state): Extension<AppState>,
    TypedHeader(cookies): TypedHeader<Cookie>,
    Json(user_ids): Json<CheckStatusRequest>,
) -> impl IntoResponse {
    debug!("处理获取好友在线状态请求: {:?}", user_ids);

    auth_with_session(&state, &cookies, move | req, _uid | async move {
        let req = req.lock().await;
        req.get_status_by_userids(&user_ids.user_ids).await
    }).await
}
