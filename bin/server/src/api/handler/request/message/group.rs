use std::collections::HashMap;

use axum::{
    Extension,
    extract::{Path, Query},
    response::IntoResponse,
};
use log::debug;

use crate::{api::handler::auth::auth_with_session, server::AppState};
use axum_extra::extract::TypedHeader;
use headers::Cookie;
use uchat_model::{
    Empty, IdMessagePair, SessionMessage,
    request::{AfterTimestampQuery, MessageRequest, RequestResponse},
};

/// 获取群聊聊天记录
#[utoipa::path(
    get,
    path = "/message/group",
    params(
        MessageRequest
    ),
    responses(
        (status = 200, description = "获取成功", body = RequestResponse<Vec<SessionMessage>>),
        (status = 401, description = "认证失败", body = RequestResponse<Empty>),
        (status = 404, description = "找不到群组", body = RequestResponse<Empty>),
        (status = 500, description = "服务器错误", body = RequestResponse<Empty>)
    ),
    tag = "request/message"
)]
pub async fn handle_get_group_message(
    Extension(state): Extension<AppState>,
    TypedHeader(cookies): TypedHeader<Cookie>,
    Query(payload): Query<MessageRequest>,
) -> impl IntoResponse {
    debug!("处理获取群聊聊天记录请求: {:?}", payload);

    auth_with_session(&state, &cookies, move | req, _uid | async move {
        let req = req.lock().await;
        req.get_group_messages(payload.id, payload.offset).await
    }).await
}

/// 获取某个群聊的最后一条消息时间戳
#[utoipa::path(
    get,
    path = "/message/group/{group_id}/latest",
    params(
        ("group_id" = u32, Path, description = "群组ID")
    ),
    responses(
        (status = 200, description = "获取成功", body = RequestResponse<Option<i64>>),
        (status = 401, description = "认证失败", body = RequestResponse<Empty>),
        (status = 404, description = "群组不存在", body = RequestResponse<Empty>),
        (status = 500, description = "服务器错误", body = RequestResponse<Empty>)
    ),
    tag = "request/message"
)]
pub async fn handle_get_latest_timestamp_of_group(
    Extension(state): Extension<AppState>,
    TypedHeader(cookies): TypedHeader<Cookie>,
    Path(group_id): Path<u32>,
) -> impl IntoResponse {
    debug!("处理获取群聊最后一条消息时间戳请求: {}", group_id);
    auth_with_session(&state, &cookies, move | req, _uid | async move {
        let req = req.lock().await;
        req.get_latest_timestamp_of_group(group_id).await
    }).await
}

/// 获取当前用户所在所有群的最后一条消息时间戳（Map）
#[utoipa::path(
    get,
    path = "/message/group/latest",
    responses(
        (status = 200, description = "获取成功", body = RequestResponse<HashMap<u32, i64>>),
        (status = 401, description = "认证失败", body = RequestResponse<Empty>),
        (status = 500, description = "服务器错误", body = RequestResponse<Empty>)
    ),
    tag = "request/message"
)]
pub async fn handle_get_latest_timestamps_of_all_groups(
    Extension(state): Extension<AppState>,
    TypedHeader(cookies): TypedHeader<Cookie>,
) -> impl IntoResponse {
    debug!("处理获取所有群聊最后一条消息时间戳请求");
    auth_with_session(&state, &cookies, move | req, uid | async move {
        let req = req.lock().await;
        req.get_latest_timestamps_of_all_groups(uid).await
    }).await
}

/// 获取当前用户所有群聊中最新的一条消息时间戳（全局最大）
#[utoipa::path(
    get,
    path = "/message/group/max",
    responses(
        (status = 200, description = "获取成功", body = RequestResponse<Option<i64>>),
        (status = 401, description = "认证失败", body = RequestResponse<Empty>),
        (status = 500, description = "服务器错误", body = RequestResponse<Empty>)
    ),
    tag = "request/message"
)]
pub async fn handle_get_latest_timestamp_of_all_group_messages(
    Extension(state): Extension<AppState>,
    TypedHeader(cookies): TypedHeader<Cookie>,
) -> impl IntoResponse {
    debug!("处理获取所有群聊最新消息时间戳请求");
    auth_with_session(&state, &cookies, move | req, uid | async move {
        let req = req.lock().await;
        req
            .get_latest_timestamp_of_all_group_messages(uid)
            .await
    }).await
}

/// 获取某个群某时间之后的消息
#[utoipa::path(
    get,
    path = "/message/group/{group_id}/after",
    params(
        ("group_id" = u32, Path, description = "群组ID"),
        AfterTimestampQuery
    ),
    responses(
        (status = 200, description = "获取成功", body = RequestResponse<Vec<SessionMessage>>),
        (status = 401, description = "认证失败", body = RequestResponse<Empty>),
        (status = 404, description = "群组不存在", body = RequestResponse<Empty>),
        (status = 500, description = "服务器错误", body = RequestResponse<Empty>)
    ),
    tag = "request/message"
)]
pub async fn handle_get_group_messages_after_timestamp(
    Extension(state): Extension<AppState>,
    TypedHeader(cookies): TypedHeader<Cookie>,
    Path(group_id): Path<u32>,
    Query(AfterTimestampQuery { timestamp, after_id, limit }): Query<AfterTimestampQuery>,
) -> impl IntoResponse {
    debug!(
        "处理获取群聊 {} 某时间之后消息请求: ts={} after_id={:?}",
        group_id, timestamp, after_id
    );
    auth_with_session(&state, &cookies, move | req, _uid | async move {
        let req = req.lock().await;
        req
            .get_group_messages_after_timestamp(group_id, timestamp, after_id, limit)
            .await
    }).await
}

/// 获取当前用户所有群中某时间之后的消息（带群 ID）
#[utoipa::path(
    get,
    path = "/message/group/after",
    params(
        AfterTimestampQuery
    ),
    responses(
        (status = 200, description = "获取成功", body = RequestResponse<Vec<IdMessagePair>>),
        (status = 401, description = "认证失败", body = RequestResponse<Empty>),
        (status = 500, description = "服务器错误", body = RequestResponse<Empty>)
    ),
    tag = "request/message"
)]
pub async fn handle_get_all_group_messages_after_timestamp(
    Extension(state): Extension<AppState>,
    TypedHeader(cookies): TypedHeader<Cookie>,
    Query(AfterTimestampQuery { timestamp, after_id, limit }): Query<AfterTimestampQuery>,
) -> impl IntoResponse {
    debug!(
        "处理获取所有群聊某时间之后消息请求: ts={} after_id={:?}",
        timestamp, after_id
    );
    auth_with_session(&state, &cookies, move | req, uid | async move {
        let req = req.lock().await;
        req
            .get_all_group_messages_after_timestamp(uid, timestamp, after_id, limit)
            .await
    }).await
}
