use axum::{Extension, Json, extract::Query, response::IntoResponse};
use axum_extra::extract::TypedHeader;
use headers::Cookie;
use uchat_model::{
    MarkConversationRead,
    request::{ConversationReadQuery, MessageChangeQuery, RequestResponse},
};

use crate::{api::handler::auth::auth_with_session, server::AppState};

/// 标记会话已读游标
#[utoipa::path(
    post,
    path = "/message/read",
    request_body = MarkConversationRead,
    responses(
        (status = 200, description = "已标记", body = uchat_model::request::RequestResponse<uchat_model::Empty>),
        (status = 401, description = "认证失败", body = uchat_model::request::RequestResponse<uchat_model::Empty>),
        (status = 403, description = "非群成员", body = uchat_model::request::RequestResponse<uchat_model::Empty>)
    ),
    tag = "request/message"
)]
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

/// 获取会话已读游标
#[utoipa::path(
    get,
    path = "/message/read",
    params(ConversationReadQuery),
    responses(
        (status = 200, description = "获取成功", body = uchat_model::request::RequestResponse<Option<uchat_model::ConversationReadCursor>>),
        (status = 401, description = "认证失败", body = uchat_model::request::RequestResponse<uchat_model::Empty>)
    ),
    tag = "request/message"
)]
pub async fn handle_get_read(
    Extension(state): Extension<AppState>,
    TypedHeader(cookies): TypedHeader<Cookie>,
    Query(query): Query<ConversationReadQuery>,
) -> impl IntoResponse {
    auth_with_session(&state, &cookies, move |req, uid| async move {
        req.get_conversation_read(uid, query.peer_id, query.is_group)
            .await
    })
    .await
}

#[allow(dead_code)]
fn _assert_response(_: RequestResponse<()>) {}

/// 获取消息编辑/撤回等变更（用于离线客户端补偿）
#[utoipa::path(
    get,
    path = "/message/changes",
    params(MessageChangeQuery),
    responses(
        (status = 200, description = "获取成功", body = uchat_model::request::RequestResponse<Vec<uchat_model::MessageChange>>),
        (status = 401, description = "认证失败", body = uchat_model::request::RequestResponse<uchat_model::Empty>)
    ),
    tag = "request/message"
)]
pub async fn handle_get_message_changes(
    Extension(state): Extension<AppState>,
    TypedHeader(cookies): TypedHeader<Cookie>,
    Query(query): Query<MessageChangeQuery>,
) -> impl IntoResponse {
    auth_with_session(&state, &cookies, move |req, uid| async move {
        req.get_message_changes(
            uid,
            query.since,
            query.after_id.unwrap_or(0),
            query.after_group.unwrap_or(false),
            query.limit,
        )
        .await
    })
    .await
}
