use axum::{Extension, Json, extract::Query, response::IntoResponse};
use axum_extra::extract::TypedHeader;
use headers::Cookie;
use uchat_model::{
    MarkConversationRead,
    request::{ConversationReadQuery, RequestResponse},
};

use crate::{api::handler::auth::auth_with_session, server::AppState};

pub async fn handle_mark_read(
    Extension(state): Extension<AppState>,
    TypedHeader(cookies): TypedHeader<Cookie>,
    Json(payload): Json<MarkConversationRead>,
) -> impl IntoResponse {
    auth_with_session(&state, &cookies, move |req, uid| async move {
        req.mark_conversation_read(
            uid,
            payload.peer_id,
            payload.is_group,
            payload.message_id,
            payload.timestamp,
        )
        .await
    })
    .await
}

pub async fn handle_get_read(
    Extension(state): Extension<AppState>,
    TypedHeader(cookies): TypedHeader<Cookie>,
    Query(query): Query<ConversationReadQuery>,
) -> impl IntoResponse {
    auth_with_session(&state, &cookies, move |req, uid| async move {
        req.get_conversation_read(uid, query.peer_id, query.is_group).await
    })
    .await
}

#[allow(dead_code)]
fn _assert_response(_: RequestResponse<()>) {}
