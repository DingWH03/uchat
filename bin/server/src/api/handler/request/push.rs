use axum::{Extension, Json};
use axum_extra::extract::TypedHeader;
use headers::Cookie;
use uchat_model::request::{PushTokenRequest, RequestResponse};

use crate::{api::handler::auth::auth_with_session, server::AppState};

#[utoipa::path(
    post,
    path = "/push/token",
    request_body = PushTokenRequest,
    responses(
        (status = 200, description = "注册成功", body = RequestResponse<uchat_model::Empty>),
        (status = 400, description = "token 非法", body = RequestResponse<uchat_model::Empty>),
        (status = 401, description = "认证失败", body = RequestResponse<uchat_model::Empty>)
    ),
    tag = "request/push"
)]
pub async fn handle_register_push_token(
    Extension(state): Extension<AppState>,
    TypedHeader(cookies): TypedHeader<Cookie>,
    Json(payload): Json<PushTokenRequest>,
) -> impl axum::response::IntoResponse {
    auth_with_session(&state, &cookies, move |req, uid| async move {
        req.register_push_token(
            uid,
            &payload.token,
            payload.platform.as_deref(),
            payload.provider.as_deref(),
        )
        .await
    })
    .await
}

#[utoipa::path(
    delete,
    path = "/push/token",
    request_body = PushTokenRequest,
    responses(
        (status = 200, description = "移除成功", body = RequestResponse<uchat_model::Empty>),
        (status = 400, description = "token 非法", body = RequestResponse<uchat_model::Empty>),
        (status = 401, description = "认证失败", body = RequestResponse<uchat_model::Empty>)
    ),
    tag = "request/push"
)]
pub async fn handle_unregister_push_token(
    Extension(state): Extension<AppState>,
    TypedHeader(cookies): TypedHeader<Cookie>,
    Json(payload): Json<PushTokenRequest>,
) -> impl axum::response::IntoResponse {
    auth_with_session(&state, &cookies, move |req, uid| async move {
        req.unregister_push_token(uid, &payload.token).await
    })
    .await
}
