use axum::{Extension, Json, response::IntoResponse};
use log::debug;

use crate::{api::handler::auth::auth_with_session, server::AppState};
use axum_extra::extract::TypedHeader;
use headers::Cookie;
use uchat_model::{
    Empty,
    request::{GroupRequest, RequestResponse},
};

/// 离开群组
#[utoipa::path(
    post,
    path = "/group/leave",
    request_body = GroupRequest,
    responses(
        (status = 200, description = "离开成功", body = RequestResponse<Empty>),
        (status = 401, description = "认证失败", body = RequestResponse<Empty>),
        (status = 400, description = "错误请求", body = RequestResponse<Empty>),
        (status = 500, description = "服务器错误", body = RequestResponse<Empty>)
    ),
    tag = "request/group"
)]
pub async fn handle_leave_group(
    Extension(state): Extension<AppState>,
    TypedHeader(cookies): TypedHeader<Cookie>,
    Json(payload): Json<GroupRequest>,
) -> impl IntoResponse {
    debug!("处理退出群聊请求: {:?}", payload);

    auth_with_session(&state, &cookies, move | req, uid | async move {
        let req = req.lock().await;
        req.leave_group(uid, payload.id).await
    }).await

}
