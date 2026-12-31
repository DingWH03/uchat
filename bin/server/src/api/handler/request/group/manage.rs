use axum::{Extension, Json, response::IntoResponse};
use axum_extra::extract::TypedHeader;
use headers::Cookie;
use uchat_model::{
    GroupAnnouncementUpdate, GroupJoinRequestReview, GroupMemberRemoval, GroupMuteAllRequest,
    GroupMuteMemberRequest, GroupNameUpdate, GroupRoleUpdate,
    request::{GroupFileDeleteRequest, GroupFilesQuery, GroupRequest, RequestResponse},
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

/// 待审批的入群申请（群主/管理员）
#[utoipa::path(
    get,
    path = "/group/join/requests",
    params(GroupRequest),
    responses(
        (status = 200, description = "获取成功", body = RequestResponse<Vec<uchat_model::GroupJoinRequestInfo>>),
        (status = 401, description = "认证失败", body = RequestResponse<uchat_model::Empty>),
        (status = 403, description = "权限不足", body = RequestResponse<uchat_model::Empty>)
    ),
    tag = "request/group"
)]
pub async fn handle_group_join_requests(
    Extension(state): Extension<AppState>,
    TypedHeader(cookies): TypedHeader<Cookie>,
    axum::extract::Query(payload): axum::extract::Query<GroupRequest>,
) -> impl IntoResponse {
    auth_with_session(&state, &cookies, move |req, uid| async move {
        req.get_group_join_requests(uid, payload.id).await
    })
    .await
}

/// 审批入群申请（群主/管理员）
#[utoipa::path(
    post,
    path = "/group/join/review",
    request_body = GroupJoinRequestReview,
    responses(
        (status = 200, description = "审批成功", body = RequestResponse<uchat_model::Empty>),
        (status = 401, description = "认证失败", body = RequestResponse<uchat_model::Empty>),
        (status = 403, description = "权限不足", body = RequestResponse<uchat_model::Empty>),
        (status = 404, description = "申请不存在", body = RequestResponse<uchat_model::Empty>)
    ),
    tag = "request/group"
)]
pub async fn handle_review_group_join_request(
    Extension(state): Extension<AppState>,
    TypedHeader(cookies): TypedHeader<Cookie>,
    Json(payload): Json<GroupJoinRequestReview>,
) -> impl IntoResponse {
    auth_with_session(&state, &cookies, move |req, uid| async move {
        req.review_group_join_request(uid, payload.group_id, payload.user_id, payload.approve)
            .await
    })
    .await
}

/// 修改群公告（群主/管理员）
#[utoipa::path(
    patch,
    path = "/group/announcement",
    request_body = GroupAnnouncementUpdate,
    responses(
        (status = 200, description = "修改成功", body = RequestResponse<uchat_model::Empty>),
        (status = 400, description = "公告非法", body = RequestResponse<uchat_model::Empty>),
        (status = 401, description = "认证失败", body = RequestResponse<uchat_model::Empty>),
        (status = 403, description = "权限不足", body = RequestResponse<uchat_model::Empty>)
    ),
    tag = "request/group"
)]
pub async fn handle_update_group_announcement(
    Extension(state): Extension<AppState>,
    TypedHeader(cookies): TypedHeader<Cookie>,
    Json(payload): Json<GroupAnnouncementUpdate>,
) -> impl IntoResponse {
    auth_with_session(&state, &cookies, move |req, uid| async move {
        req.update_group_announcement(uid, payload.group_id, &payload.announcement)
            .await
    })
    .await
}

/// 设置群成员禁言（群主/管理员）
#[utoipa::path(
    post,
    path = "/group/mute/member",
    request_body = GroupMuteMemberRequest,
    responses(
        (status = 200, description = "设置成功", body = RequestResponse<uchat_model::Empty>),
        (status = 401, description = "认证失败", body = RequestResponse<uchat_model::Empty>),
        (status = 403, description = "权限不足", body = RequestResponse<uchat_model::Empty>)
    ),
    tag = "request/group"
)]
pub async fn handle_set_group_member_mute(
    Extension(state): Extension<AppState>,
    TypedHeader(cookies): TypedHeader<Cookie>,
    Json(payload): Json<GroupMuteMemberRequest>,
) -> impl IntoResponse {
    auth_with_session(&state, &cookies, move |req, uid| async move {
        req.set_group_member_mute(uid, payload.group_id, payload.user_id, payload.mute_seconds)
            .await
    })
    .await
}

/// 设置群全员禁言（群主/管理员）
#[utoipa::path(
    post,
    path = "/group/mute/all",
    request_body = GroupMuteAllRequest,
    responses(
        (status = 200, description = "设置成功", body = RequestResponse<uchat_model::Empty>),
        (status = 401, description = "认证失败", body = RequestResponse<uchat_model::Empty>),
        (status = 403, description = "权限不足", body = RequestResponse<uchat_model::Empty>)
    ),
    tag = "request/group"
)]
pub async fn handle_set_group_mute_all(
    Extension(state): Extension<AppState>,
    TypedHeader(cookies): TypedHeader<Cookie>,
    Json(payload): Json<GroupMuteAllRequest>,
) -> impl IntoResponse {
    auth_with_session(&state, &cookies, move |req, uid| async move {
        req.set_group_mute_all(uid, payload.group_id, payload.muted)
            .await
    })
    .await
}

/// 群文件/媒体列表
#[utoipa::path(
    get,
    path = "/group/files",
    params(GroupFilesQuery),
    responses(
        (status = 200, description = "获取成功", body = RequestResponse<Vec<uchat_model::GroupFileInfo>>),
        (status = 401, description = "认证失败", body = RequestResponse<uchat_model::Empty>),
        (status = 403, description = "非群成员", body = RequestResponse<uchat_model::Empty>)
    ),
    tag = "request/group"
)]
pub async fn handle_group_files(
    Extension(state): Extension<AppState>,
    TypedHeader(cookies): TypedHeader<Cookie>,
    axum::extract::Query(query): axum::extract::Query<GroupFilesQuery>,
) -> impl IntoResponse {
    auth_with_session(&state, &cookies, move |req, uid| async move {
        req.get_group_files(uid, query.id, query.before_ts, query.before_id, query.limit)
            .await
    })
    .await
}

#[allow(dead_code)]
fn _assert_response(_: RequestResponse<()>) {}

#[utoipa::path(
    delete,
    path = "/group/files",
    request_body = GroupFileDeleteRequest,
    responses(
        (status = 200, description = "删除成功", body = RequestResponse<uchat_model::Empty>),
        (status = 401, description = "认证失败", body = RequestResponse<uchat_model::Empty>),
        (status = 403, description = "权限不足", body = RequestResponse<uchat_model::Empty>)
    ),
    tag = "request/group"
)]
pub async fn handle_delete_group_file(
    Extension(state): Extension<AppState>,
    TypedHeader(cookies): TypedHeader<Cookie>,
    axum::Json(payload): axum::Json<GroupFileDeleteRequest>,
) -> impl IntoResponse {
    auth_with_session(&state, &cookies, move |req, uid| async move {
        req.delete_group_file(uid, payload.group_id, payload.message_id)
            .await
    })
    .await
}
