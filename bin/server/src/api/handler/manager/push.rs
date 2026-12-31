use crate::server::AppState;
use axum::{Extension, extract::Query, response::IntoResponse};
use axum_extra::extract::TypedHeader;
use headers::Cookie;
use uchat_model::{DeadLetterIdQuery, DeadLetterQuery, ManagerResponse, PushDeadLetterInfo};

#[utoipa::path(
    get,
    path = "/manager/push/dead-letters",
    params(DeadLetterQuery),
    responses(
        (status = 200, description = "获取成功", body = ManagerResponse<Vec<PushDeadLetterInfo>>),
        (status = 401, description = "认证失败", body = ManagerResponse<uchat_model::Empty>),
        (status = 403, description = "权限不足", body = ManagerResponse<uchat_model::Empty>)
    ),
    tag = "manager/push"
)]
pub async fn handle_list_dead_letters(
    Extension(state): Extension<AppState>,
    TypedHeader(cookies): TypedHeader<Cookie>,
    Query(query): Query<DeadLetterQuery>,
) -> impl IntoResponse {
    let Some(session_id) = cookies.get("session_id") else {
        return ManagerResponse::<()>::unauthorized().into_response();
    };
    match state.manager.check_session_role(session_id).await {
        Some(role) if role.is_admin() => state
            .manager
            .list_push_dead_letters(query.limit.unwrap_or(50), query.offset.unwrap_or(0))
            .await
            .into_response(),
        Some(_) => ManagerResponse::<()>::forbidden().into_response(),
        None => ManagerResponse::<()>::unauthorized().into_response(),
    }
}

#[utoipa::path(
    post,
    path = "/manager/push/dead-letters/retry",
    params(DeadLetterIdQuery),
    responses(
        (status = 200, description = "重新入队成功", body = ManagerResponse<u64>),
        (status = 401, description = "认证失败", body = ManagerResponse<uchat_model::Empty>),
        (status = 403, description = "权限不足", body = ManagerResponse<uchat_model::Empty>)
    ),
    tag = "manager/push"
)]
pub async fn handle_retry_dead_letter(
    Extension(state): Extension<AppState>,
    TypedHeader(cookies): TypedHeader<Cookie>,
    Query(query): Query<DeadLetterIdQuery>,
) -> impl IntoResponse {
    let Some(session_id) = cookies.get("session_id") else {
        return ManagerResponse::<()>::unauthorized().into_response();
    };
    match state.manager.check_session_role(session_id).await {
        Some(role) if role.is_admin() => state
            .manager
            .retry_push_dead_letter(query.id)
            .await
            .into_response(),
        Some(_) => ManagerResponse::<()>::forbidden().into_response(),
        None => ManagerResponse::<()>::unauthorized().into_response(),
    }
}

#[utoipa::path(
    delete,
    path = "/manager/push/dead-letters",
    params(DeadLetterIdQuery),
    responses(
        (status = 200, description = "删除成功", body = ManagerResponse<u64>),
        (status = 401, description = "认证失败", body = ManagerResponse<uchat_model::Empty>),
        (status = 403, description = "权限不足", body = ManagerResponse<uchat_model::Empty>)
    ),
    tag = "manager/push"
)]
pub async fn handle_delete_dead_letter(
    Extension(state): Extension<AppState>,
    TypedHeader(cookies): TypedHeader<Cookie>,
    Query(query): Query<DeadLetterIdQuery>,
) -> impl IntoResponse {
    let Some(session_id) = cookies.get("session_id") else {
        return ManagerResponse::<()>::unauthorized().into_response();
    };
    match state.manager.check_session_role(session_id).await {
        Some(role) if role.is_admin() => state
            .manager
            .delete_push_dead_letter(query.id)
            .await
            .into_response(),
        Some(_) => ManagerResponse::<()>::forbidden().into_response(),
        None => ManagerResponse::<()>::unauthorized().into_response(),
    }
}
