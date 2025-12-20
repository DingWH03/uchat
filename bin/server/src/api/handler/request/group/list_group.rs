use axum::{Extension, response::IntoResponse};
use log::debug;

use crate::{api::handler::auth::auth_with_session, server::AppState};
use axum_extra::extract::TypedHeader;
use headers::Cookie;
use uchat_model::{Empty, GroupSimpleInfo, request::RequestResponse};

/// 获取群组列表
#[utoipa::path(
    get,
    path = "/group/list",
    responses(
        (status = 200, description = "获取成功", body = RequestResponse<Vec<GroupSimpleInfo>>),
        (status = 401, description = "认证失败", body = RequestResponse<Empty>),
        (status = 500, description = "服务器错误", body = RequestResponse<Empty>)
    ),
    tag = "request/group"
)]
pub async fn handle_list_group(
    Extension(state): Extension<AppState>,
    TypedHeader(cookies): TypedHeader<Cookie>,
) -> impl IntoResponse {
    debug!("处理获取群组列表请求");

    auth_with_session(&state, &cookies, move | req, uid | async move {
        let req = req.lock().await;
        req.get_groups(uid).await
    }).await
}
