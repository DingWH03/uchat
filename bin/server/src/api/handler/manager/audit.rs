use crate::server::AppState;
use axum::{Extension, extract::Query, response::IntoResponse};
use axum_extra::extract::TypedHeader;
use headers::Cookie;
use uchat_model::{AuditLogEntry, AuditLogQuery, ManagerResponse};

#[utoipa::path(
    get,
    path = "/manager/audit-logs",
    params(AuditLogQuery),
    responses(
        (status = 200, description = "获取成功", body = ManagerResponse<Vec<AuditLogEntry>>),
        (status = 401, description = "认证失败", body = ManagerResponse<uchat_model::Empty>),
        (status = 403, description = "权限不足", body = ManagerResponse<uchat_model::Empty>)
    ),
    tag = "manager/audit"
)]
pub async fn handle_list_audit_logs(
    Extension(state): Extension<AppState>,
    TypedHeader(cookies): TypedHeader<Cookie>,
    Query(query): Query<AuditLogQuery>,
) -> impl IntoResponse {
    let Some(session_id) = cookies.get("session_id") else {
        return ManagerResponse::<()>::unauthorized().into_response();
    };
    match state.manager.check_session_role(session_id).await {
        Some(role) if role.is_admin() => state
            .manager
            .list_audit_logs(
                query.limit.unwrap_or(50),
                query.offset.unwrap_or(0),
                query.action,
            )
            .await
            .into_response(),
        Some(_) => ManagerResponse::<()>::forbidden().into_response(),
        None => ManagerResponse::<()>::unauthorized().into_response(),
    }
}
