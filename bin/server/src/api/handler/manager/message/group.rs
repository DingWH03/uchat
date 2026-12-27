use crate::server::AppState;
use axum::{
    extract::{Extension, Query},
    response::IntoResponse,
};
use axum_extra::extract::TypedHeader;
use headers::Cookie;
use uchat_model::manager::{DeleteMessageRequest, GetMessageRequest, GetRecentMessageRequest};

/// 查看服务器近期群聊消息
#[utoipa::path(
    get,
    path = "/manager/message/group/recent",
    params(GetRecentMessageRequest),
    responses(
        (status = 200, description = "获取成功", body = uchat_model::ManagerResponse<Vec<uchat_model::PreviewGroupMessage>>),
        (status = 401, description = "认证失败", body = uchat_model::ManagerResponse<uchat_model::Empty>),
        (status = 403, description = "权限不足", body = uchat_model::ManagerResponse<uchat_model::Empty>)
    ),
    tag = "manager/message"
)]
pub async fn handle_manager_get_recent_group_messages(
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

/// 获取单条群聊消息详情
#[utoipa::path(
    get,
    path = "/manager/message/group",
    params(GetMessageRequest),
    responses(
        (status = 200, description = "获取成功", body = uchat_model::ManagerResponse<uchat_model::FullGroupMessage>),
        (status = 401, description = "认证失败", body = uchat_model::ManagerResponse<uchat_model::Empty>),
        (status = 403, description = "权限不足", body = uchat_model::ManagerResponse<uchat_model::Empty>)
    ),
    tag = "manager/message"
)]
pub async fn handle_manager_get_group_message(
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

/// 删除群聊消息
#[utoipa::path(
    delete,
    path = "/manager/message/group",
    params(DeleteMessageRequest),
    responses(
        (status = 200, description = "删除成功", body = uchat_model::ManagerResponse<u64>),
        (status = 401, description = "认证失败", body = uchat_model::ManagerResponse<uchat_model::Empty>),
        (status = 403, description = "权限不足", body = uchat_model::ManagerResponse<uchat_model::Empty>)
    ),
    tag = "manager/message"
)]
pub async fn handle_manager_delete_group_message(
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
