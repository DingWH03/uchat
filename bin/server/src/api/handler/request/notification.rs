use axum::{Extension, Json, extract::Query, response::IntoResponse};
use axum_extra::extract::TypedHeader;
use headers::Cookie;
use uchat_model::request::{
    ConversationMuteRequest, RequestResponse, UpdateNotificationSettingsRequest,
};

use crate::{api::handler::auth::auth_with_session, server::AppState};

#[derive(Debug, serde::Deserialize, utoipa::IntoParams)]
pub struct ConversationMuteQuery {
    pub peer_id: u32,
    pub is_group: bool,
}

#[utoipa::path(
    get,
    path = "/user/notification-settings",
    responses(
        (status = 200, description = "获取成功", body = RequestResponse<uchat_model::NotificationSettings>),
        (status = 401, description = "认证失败", body = RequestResponse<uchat_model::Empty>)
    ),
    tag = "request/user"
)]
pub async fn handle_get_notification_settings(
    Extension(state): Extension<AppState>,
    TypedHeader(cookies): TypedHeader<Cookie>,
) -> impl IntoResponse {
    auth_with_session(&state, &cookies, move |req, uid| async move {
        req.get_notification_settings(uid).await
    })
    .await
}

#[utoipa::path(
    put,
    path = "/user/notification-settings",
    request_body = UpdateNotificationSettingsRequest,
    responses(
        (status = 200, description = "保存成功", body = RequestResponse<uchat_model::NotificationSettings>),
        (status = 401, description = "认证失败", body = RequestResponse<uchat_model::Empty>)
    ),
    tag = "request/user"
)]
pub async fn handle_update_notification_settings(
    Extension(state): Extension<AppState>,
    TypedHeader(cookies): TypedHeader<Cookie>,
    Json(payload): Json<UpdateNotificationSettingsRequest>,
) -> impl IntoResponse {
    auth_with_session(&state, &cookies, move |req, uid| async move {
        req.update_notification_settings(uid, payload.push_enabled, payload.dnd_until)
            .await
    })
    .await
}

#[utoipa::path(
    get,
    path = "/message/mute",
    params(ConversationMuteQuery),
    responses(
        (status = 200, description = "获取成功", body = RequestResponse<uchat_model::ConversationMuteInfo>),
        (status = 401, description = "认证失败", body = RequestResponse<uchat_model::Empty>)
    ),
    tag = "request/message"
)]
pub async fn handle_get_conversation_mute(
    Extension(state): Extension<AppState>,
    TypedHeader(cookies): TypedHeader<Cookie>,
    Query(query): Query<ConversationMuteQuery>,
) -> impl IntoResponse {
    auth_with_session(&state, &cookies, move |req, uid| async move {
        req.get_conversation_mute(uid, query.peer_id, query.is_group)
            .await
    })
    .await
}

#[utoipa::path(
    post,
    path = "/message/mute",
    request_body = ConversationMuteRequest,
    responses(
        (status = 200, description = "保存成功", body = RequestResponse<uchat_model::ConversationMuteInfo>),
        (status = 401, description = "认证失败", body = RequestResponse<uchat_model::Empty>)
    ),
    tag = "request/message"
)]
pub async fn handle_set_conversation_mute(
    Extension(state): Extension<AppState>,
    TypedHeader(cookies): TypedHeader<Cookie>,
    Json(payload): Json<ConversationMuteRequest>,
) -> impl IntoResponse {
    auth_with_session(&state, &cookies, move |req, uid| async move {
        req.set_conversation_mute(
            uid,
            payload.peer_id,
            payload.is_group,
            payload.muted,
            payload.muted_until,
        )
        .await
    })
    .await
}

#[allow(dead_code)]
fn _assert_response(_: RequestResponse<()>) {}
