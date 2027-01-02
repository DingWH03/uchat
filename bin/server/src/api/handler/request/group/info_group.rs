use axum::{Extension, extract::Query, response::IntoResponse};
use log::debug;

use crate::{api::handler::auth::auth_with_session, server::AppState};
use axum_extra::extract::TypedHeader;
use headers::Cookie;
use uchat_model::{
    Empty, GroupDetailedInfo,
    request::{GroupRequest, RequestResponse},
};

/// 获取群组信息（群成员可见完整信息，非成员仅返回群名称与人数用于加群预览）
#[utoipa::path(
    get,
    path = "/group/info",
    params(
        GroupRequest
    ),
    responses(
        (status = 200, description = "获取成功", body = RequestResponse<GroupDetailedInfo>),
        (status = 401, description = "认证失败", body = RequestResponse<Empty>),
        (status = 404, description = "找不到群组", body = RequestResponse<Empty>),
        (status = 500, description = "服务器错误", body = RequestResponse<Empty>)
    ),
    tag = "request/group"
)]
pub async fn handle_info_group(
    Extension(state): Extension<AppState>,
    TypedHeader(cookies): TypedHeader<Cookie>,
    Query(payload): Query<GroupRequest>,
) -> impl IntoResponse {
    debug!("处理查看群组信息请求: {:?}", payload);

    auth_with_session(&state, &cookies, move |req, uid| async move {
        req.get_groupinfo(uid, payload.id).await
    })
    .await
}
