use axum::{Extension, Json, response::IntoResponse};
use axum_extra::extract::TypedHeader;
use headers::Cookie;
use uchat_model::{
    GroupMemberRemoval, GroupNameUpdate, GroupRoleUpdate,
    request::{GroupRequest, RequestResponse},
};

use crate::{api::handler::auth::auth_with_session, server::AppState};

/// 获取群成员及角色列表
#[utoipa::path(
    get,
    path = "/group/members/detail",
    params(GroupRequest),
    responses(
        (status = 200, description = "获取成功", body = uchat_model::request::RequestResponse<Vec<uchat_model::GroupMemberInfo>>),
        (status = 401, description = "认证失败", body = uchat_model::request::RequestResponse<uchat_model::Empty>),
        (status = 403, description = "非群成员", body = uchat_model::request::RequestResponse<uchat_model::Empty>)
    ),
    tag = "request/group"
)]
pub async fn handle_group_members_detail(
    Extension(state): Extension<AppState>,
    TypedHeader(cookies): TypedHeader<Cookie>,
    axum::extract::Query(payload): axum::extract::Query<GroupRequest>,
) -> impl IntoResponse {
    auth_with_session(&state, &cookies, move |req, uid| async move {
        req.get_group_members_detailed(uid, payload.id).await
    })
    .await
}

/// 修改群名称（群主/管理员）
#[utoipa::path(
    patch,
    path = "/group/info",
    request_body = GroupNameUpdate,
    responses(
        (status = 200, description = "修改成功", body = uchat_model::request::RequestResponse<uchat_model::Empty>),
        (status = 400, description = "群名称非法", body = uchat_model::request::RequestResponse<uchat_model::Empty>),
        (status = 401, description = "认证失败", body = uchat_model::request::RequestResponse<uchat_model::Empty>),
        (status = 403, description = "权限不足", body = uchat_model::request::RequestResponse<uchat_model::Empty>)
    ),
    tag = "request/group"
)]
pub async fn handle_update_group_name(
    Extension(state): Extension<AppState>,
    TypedHeader(cookies): TypedHeader<Cookie>,
    Json(payload): Json<GroupNameUpdate>,
) -> impl IntoResponse {
    auth_with_session(&state, &cookies, move |req, uid| async move {
        req.update_group_name(uid, payload.group_id, &payload.title)
            .await
    })
    .await
}

/// 移出群成员（群主/管理员）
#[utoipa::path(
    post,
    path = "/group/member/remove",
    request_body = GroupMemberRemoval,
    responses(
        (status = 200, description = "移除成功", body = uchat_model::request::RequestResponse<uchat_model::Empty>),
        (status = 401, description = "认证失败", body = uchat_model::request::RequestResponse<uchat_model::Empty>),
        (status = 403, description = "权限不足", body = uchat_model::request::RequestResponse<uchat_model::Empty>),
        (status = 404, description = "成员不存在", body = uchat_model::request::RequestResponse<uchat_model::Empty>)
    ),
    tag = "request/group"
)]
pub async fn handle_remove_group_member(
    Extension(state): Extension<AppState>,
    TypedHeader(cookies): TypedHeader<Cookie>,
    Json(payload): Json<GroupMemberRemoval>,
) -> impl IntoResponse {
    auth_with_session(&state, &cookies, move |req, uid| async move {
        req.remove_group_member(uid, payload.group_id, payload.user_id)
            .await
    })
    .await
}

/// 设置群成员角色（仅群主）
#[utoipa::path(
    post,
    path = "/group/role",
    request_body = GroupRoleUpdate,
    responses(
        (status = 200, description = "设置成功", body = uchat_model::request::RequestResponse<uchat_model::Empty>),
        (status = 400, description = "角色非法", body = uchat_model::request::RequestResponse<uchat_model::Empty>),
        (status = 401, description = "认证失败", body = uchat_model::request::RequestResponse<uchat_model::Empty>),
        (status = 403, description = "权限不足", body = uchat_model::request::RequestResponse<uchat_model::Empty>)
    ),
    tag = "request/group"
)]
pub async fn handle_set_group_role(
    Extension(state): Extension<AppState>,
    TypedHeader(cookies): TypedHeader<Cookie>,
    Json(payload): Json<GroupRoleUpdate>,
) -> impl IntoResponse {
    auth_with_session(&state, &cookies, move |req, uid| async move {
        req.set_group_role(uid, payload.group_id, payload.user_id, &payload.role)
            .await
    })
    .await
}

#[allow(dead_code)]
fn _assert_response(_: RequestResponse<()>) {}
