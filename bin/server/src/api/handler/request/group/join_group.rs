use axum::{Extension, Json, response::IntoResponse};
use log::debug;

use crate::{api::handler::auth::auth_with_session, server::AppState};
use axum_extra::extract::TypedHeader;
use headers::Cookie;
use uchat_model::{
    Empty,
    request::{GroupRequest, RequestResponse},
};

/// 加入群组
#[utoipa::path(
    post,
    path = "/group/join",
    request_body = GroupRequest,
    responses(
        (status = 200, description = "加入成功", body = RequestResponse<Empty>),
        (status = 401, description = "认证失败", body = RequestResponse<Empty>),
        (status = 400, description = "找不到群组", body = RequestResponse<Empty>),
        (status = 500, description = "服务器错误", body = RequestResponse<Empty>)
    ),
    tag = "request/group"
)]
pub async fn handle_join_group(
    Extension(state): Extension<AppState>,
    TypedHeader(cookies): TypedHeader<Cookie>,
    Json(payload): Json<GroupRequest>,
) -> impl IntoResponse {
    debug!("处理加入群聊请求: {:?}", payload);

    auth_with_session(&state, &cookies, move | req, user_id | async move {
        let req = req.lock().await;
        req.join_group(user_id, payload.id).await
    }).await

}
