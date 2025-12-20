use axum::{Extension, Json, response::IntoResponse};
use log::debug;

use crate::{api::handler::auth::auth_with_session, server::AppState};
use axum_extra::extract::TypedHeader;
use headers::Cookie;
use uchat_model::{
    Empty,
    request::{CreateGroupRequest, RequestResponse},
};

/// 创建群组
#[utoipa::path(
    post,
    path = "/group/new",
    request_body = CreateGroupRequest,
    responses(
        (status = 200, description = "创建成功", body = RequestResponse<u32>),
        (status = 401, description = "认证失败", body = RequestResponse<Empty>),
        (status = 500, description = "服务器错误", body = RequestResponse<Empty>)
    ),
    tag = "request/group"
)]
pub async fn handle_creat_group(
    Extension(state): Extension<AppState>,
    TypedHeader(cookies): TypedHeader<Cookie>,
    Json(payload): Json<CreateGroupRequest>,
) -> impl IntoResponse {
    debug!("处理创建群聊请求: {:?}", payload);

    auth_with_session(&state, &cookies, move | req, uid | async move {
        let req = req.lock().await;
        req.create_group(uid, &payload.group_name, payload.members).await
    }).await
}
