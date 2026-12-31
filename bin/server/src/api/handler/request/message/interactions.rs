use axum::{Extension, Json, extract::Query, response::IntoResponse};
use axum_extra::extract::TypedHeader;
use headers::Cookie;
use uchat_model::request::{
    ConversationReactionsQuery, ExportMessagesQuery, FavoriteMessageRequest, FavoritesQuery,
    ForwardMessagesRequest, GlobalSearchQuery, MessageReactionQuery, PinMessageRequest,
    PinnedMessagesQuery, RequestResponse, ServerSearchQuery, SetReactionRequest,
};

use crate::{api::handler::auth::auth_with_session, server::AppState};

#[utoipa::path(
    post,
    path = "/message/reaction",
    request_body = SetReactionRequest,
    responses(
        (status = 200, description = "操作成功", body = RequestResponse<Vec<uchat_model::ReactionGroup>>),
        (status = 401, description = "认证失败", body = RequestResponse<uchat_model::Empty>)
    ),
    tag = "request/message"
)]
pub async fn handle_set_reaction(
    Extension(state): Extension<AppState>,
    TypedHeader(cookies): TypedHeader<Cookie>,
    Json(payload): Json<SetReactionRequest>,
) -> impl IntoResponse {
    auth_with_session(&state, &cookies, move |req, uid| async move {
        req.set_message_reaction(
            uid,
            payload.message_id,
            payload.is_group,
            &payload.emoji,
            payload.enabled,
        )
        .await
    })
    .await
}

#[utoipa::path(
    get,
    path = "/message/reaction",
    params(MessageReactionQuery),
    responses(
        (status = 200, description = "获取成功", body = RequestResponse<Vec<uchat_model::ReactionGroup>>),
        (status = 401, description = "认证失败", body = RequestResponse<uchat_model::Empty>)
    ),
    tag = "request/message"
)]
pub async fn handle_get_reactions(
    Extension(state): Extension<AppState>,
    TypedHeader(cookies): TypedHeader<Cookie>,
    Query(query): Query<MessageReactionQuery>,
) -> impl IntoResponse {
    auth_with_session(&state, &cookies, move |req, uid| async move {
        req.get_message_reactions(uid, query.message_id, query.is_group)
            .await
    })
    .await
}

#[utoipa::path(
    get,
    path = "/message/reactions",
    params(ConversationReactionsQuery),
    responses(
        (status = 200, description = "获取成功", body = RequestResponse<Vec<uchat_model::MessageReactionUpdate>>),
        (status = 401, description = "认证失败", body = RequestResponse<uchat_model::Empty>)
    ),
    tag = "request/message"
)]
pub async fn handle_list_conversation_reactions(
    Extension(state): Extension<AppState>,
    TypedHeader(cookies): TypedHeader<Cookie>,
    Query(query): Query<ConversationReactionsQuery>,
) -> impl IntoResponse {
    auth_with_session(&state, &cookies, move |req, uid| async move {
        req.list_conversation_reactions(uid, query.peer_id, query.is_group)
            .await
    })
    .await
}

#[utoipa::path(
    post,
    path = "/message/favorite",
    request_body = FavoriteMessageRequest,
    responses(
        (status = 200, description = "操作成功", body = RequestResponse<uchat_model::Empty>),
        (status = 401, description = "认证失败", body = RequestResponse<uchat_model::Empty>)
    ),
    tag = "request/message"
)]
pub async fn handle_set_favorite(
    Extension(state): Extension<AppState>,
    TypedHeader(cookies): TypedHeader<Cookie>,
    Json(payload): Json<FavoriteMessageRequest>,
) -> impl IntoResponse {
    auth_with_session(&state, &cookies, move |req, uid| async move {
        req.set_message_favorite(uid, payload.message_id, payload.is_group, payload.favorite)
            .await
    })
    .await
}

#[utoipa::path(
    get,
    path = "/message/favorites",
    params(FavoritesQuery),
    responses(
        (status = 200, description = "获取成功", body = RequestResponse<Vec<uchat_model::FavoriteMessage>>),
        (status = 401, description = "认证失败", body = RequestResponse<uchat_model::Empty>)
    ),
    tag = "request/message"
)]
pub async fn handle_list_favorites(
    Extension(state): Extension<AppState>,
    TypedHeader(cookies): TypedHeader<Cookie>,
    Query(query): Query<FavoritesQuery>,
) -> impl IntoResponse {
    auth_with_session(&state, &cookies, move |req, uid| async move {
        req.list_message_favorites(uid, &query).await
    })
    .await
}

#[utoipa::path(
    post,
    path = "/message/pin",
    request_body = PinMessageRequest,
    responses(
        (status = 200, description = "操作成功", body = RequestResponse<uchat_model::Empty>),
        (status = 401, description = "认证失败", body = RequestResponse<uchat_model::Empty>)
    ),
    tag = "request/message"
)]
pub async fn handle_set_pin(
    Extension(state): Extension<AppState>,
    TypedHeader(cookies): TypedHeader<Cookie>,
    Json(payload): Json<PinMessageRequest>,
) -> impl IntoResponse {
    auth_with_session(&state, &cookies, move |req, uid| async move {
        req.set_message_pin(uid, payload.message_id, payload.is_group, payload.pinned)
            .await
    })
    .await
}

#[utoipa::path(
    get,
    path = "/message/pins",
    params(PinnedMessagesQuery),
    responses(
        (status = 200, description = "获取成功", body = RequestResponse<Vec<uchat_model::SessionMessage>>),
        (status = 401, description = "认证失败", body = RequestResponse<uchat_model::Empty>)
    ),
    tag = "request/message"
)]
pub async fn handle_list_pins(
    Extension(state): Extension<AppState>,
    TypedHeader(cookies): TypedHeader<Cookie>,
    Query(query): Query<PinnedMessagesQuery>,
) -> impl IntoResponse {
    auth_with_session(&state, &cookies, move |req, uid| async move {
        req.list_pinned_messages(uid, &query).await
    })
    .await
}

#[utoipa::path(
    post,
    path = "/message/forward",
    request_body = ForwardMessagesRequest,
    responses(
        (status = 200, description = "转发成功", body = RequestResponse<Vec<uchat_model::SessionMessage>>),
        (status = 400, description = "参数非法", body = RequestResponse<uchat_model::Empty>),
        (status = 401, description = "认证失败", body = RequestResponse<uchat_model::Empty>)
    ),
    tag = "request/message"
)]
pub async fn handle_forward_messages(
    Extension(state): Extension<AppState>,
    TypedHeader(cookies): TypedHeader<Cookie>,
    Json(payload): Json<ForwardMessagesRequest>,
) -> impl IntoResponse {
    auth_with_session(&state, &cookies, move |req, uid| async move {
        req.forward_messages(uid, &payload).await
    })
    .await
}

#[utoipa::path(
    get,
    path = "/message/search",
    params(ServerSearchQuery),
    responses(
        (status = 200, description = "获取成功", body = RequestResponse<Vec<uchat_model::SessionMessage>>),
        (status = 400, description = "关键字非法", body = RequestResponse<uchat_model::Empty>),
        (status = 401, description = "认证失败", body = RequestResponse<uchat_model::Empty>)
    ),
    tag = "request/message"
)]
pub async fn handle_search_conversation(
    Extension(state): Extension<AppState>,
    TypedHeader(cookies): TypedHeader<Cookie>,
    Query(query): Query<ServerSearchQuery>,
) -> impl IntoResponse {
    auth_with_session(&state, &cookies, move |req, uid| async move {
        req.search_conversation_messages(uid, &query).await
    })
    .await
}

#[utoipa::path(
    get,
    path = "/message/search/global",
    params(GlobalSearchQuery),
    responses(
        (status = 200, description = "获取成功", body = RequestResponse<Vec<uchat_model::GlobalSearchHit>>),
        (status = 400, description = "关键字非法", body = RequestResponse<uchat_model::Empty>),
        (status = 401, description = "认证失败", body = RequestResponse<uchat_model::Empty>)
    ),
    tag = "request/message"
)]
pub async fn handle_search_global_messages(
    Extension(state): Extension<AppState>,
    TypedHeader(cookies): TypedHeader<Cookie>,
    Query(query): Query<GlobalSearchQuery>,
) -> impl IntoResponse {
    auth_with_session(&state, &cookies, move |req, uid| async move {
        req.search_global_messages(uid, &query).await
    })
    .await
}

#[utoipa::path(
    get,
    path = "/message/export",
    params(ExportMessagesQuery),
    responses(
        (status = 200, description = "获取成功", body = RequestResponse<Vec<uchat_model::SessionMessage>>),
        (status = 401, description = "认证失败", body = RequestResponse<uchat_model::Empty>),
        (status = 403, description = "非群成员", body = RequestResponse<uchat_model::Empty>)
    ),
    tag = "request/message"
)]
pub async fn handle_export_messages(
    Extension(state): Extension<AppState>,
    TypedHeader(cookies): TypedHeader<Cookie>,
    Query(query): Query<ExportMessagesQuery>,
) -> impl IntoResponse {
    auth_with_session(&state, &cookies, move |req, uid| async move {
        req.export_conversation_messages(uid, &query).await
    })
    .await
}

#[allow(dead_code)]
fn _assert_response(_: RequestResponse<()>) {}
