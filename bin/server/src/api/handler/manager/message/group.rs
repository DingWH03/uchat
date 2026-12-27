use crate::server::AppState;
use axum::{
    extract::{Extension, Query},
    response::IntoResponse,
};
use axum_extra::extract::TypedHeader;
use headers::Cookie;
use uchat_model::manager::{DeleteMessageRequest, GetMessageRequest, GetRecentMessageRequest};

pub async fn handle_get_recent_group_messages(
    Extension(state): Extension<AppState>,
    TypedHeader(cookies): TypedHeader<Cookie>,
    Query(payload): Query<GetRecentMessageRequest>,
) -> impl IntoResponse {
    let Some(session_id) = cookies.get("session_id") else {
        return uchat_model::ManagerResponse::<()>::unauthorized().into_response();
    };
    match state.manager.check_session_role(session_id).await {
        Some(role) if role.is_admin() => state
            .manager
            .get_recent_group_messages(payload.count, payload.offset)
            .await
            .into_response(),
        Some(_) => uchat_model::ManagerResponse::<()>::forbidden().into_response(),
        None => uchat_model::ManagerResponse::<()>::unauthorized().into_response(),
    }
}

pub async fn handle_get_group_message(
    Extension(state): Extension<AppState>,
    TypedHeader(cookies): TypedHeader<Cookie>,
    Query(payload): Query<GetMessageRequest>,
) -> impl IntoResponse {
    let Some(session_id) = cookies.get("session_id") else {
        return uchat_model::ManagerResponse::<()>::unauthorized().into_response();
    };
    match state.manager.check_session_role(session_id).await {
        Some(role) if role.is_admin() => state
            .manager
            .get_group_message(payload.message_id)
            .await
            .into_response(),
        Some(_) => uchat_model::ManagerResponse::<()>::forbidden().into_response(),
        None => uchat_model::ManagerResponse::<()>::unauthorized().into_response(),
    }
}

pub async fn handle_delete_group_message(
    Extension(state): Extension<AppState>,
    TypedHeader(cookies): TypedHeader<Cookie>,
    Query(payload): Query<DeleteMessageRequest>,
) -> impl IntoResponse {
    let Some(session_id) = cookies.get("session_id") else {
        return uchat_model::ManagerResponse::<()>::unauthorized().into_response();
    };
    match state.manager.check_session_role(session_id).await {
        Some(role) if role.is_admin() => state
            .manager
            .delete_group_message(payload.message_id)
            .await
            .into_response(),
        Some(_) => uchat_model::ManagerResponse::<()>::forbidden().into_response(),
        None => uchat_model::ManagerResponse::<()>::unauthorized().into_response(),
    }
}
