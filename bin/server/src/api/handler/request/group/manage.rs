use axum::{Extension, Json, response::IntoResponse};
use axum_extra::extract::TypedHeader;
use headers::Cookie;
use uchat_model::{
    GroupMemberRemoval, GroupNameUpdate, GroupRoleUpdate,
    request::{GroupRequest, RequestResponse},
};

use crate::{api::handler::auth::auth_with_session, server::AppState};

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

pub async fn handle_update_group_name(
    Extension(state): Extension<AppState>,
    TypedHeader(cookies): TypedHeader<Cookie>,
    Json(payload): Json<GroupNameUpdate>,
) -> impl IntoResponse {
    auth_with_session(&state, &cookies, move |req, uid| async move {
        req.update_group_name(uid, payload.group_id, &payload.title).await
    })
    .await
}

pub async fn handle_remove_group_member(
    Extension(state): Extension<AppState>,
    TypedHeader(cookies): TypedHeader<Cookie>,
    Json(payload): Json<GroupMemberRemoval>,
) -> impl IntoResponse {
    auth_with_session(&state, &cookies, move |req, uid| async move {
        req.remove_group_member(uid, payload.group_id, payload.user_id).await
    })
    .await
}

pub async fn handle_set_group_role(
    Extension(state): Extension<AppState>,
    TypedHeader(cookies): TypedHeader<Cookie>,
    Json(payload): Json<GroupRoleUpdate>,
) -> impl IntoResponse {
    auth_with_session(&state, &cookies, move |req, uid| async move {
        req.set_group_role(uid, payload.group_id, payload.user_id, &payload.role).await
    })
    .await
}

#[allow(dead_code)]
fn _assert_response(_: RequestResponse<()>) {}
