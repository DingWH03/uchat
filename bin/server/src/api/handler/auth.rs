use std::sync::Arc;

use crate::{api::request::Request, server::AppState};
use axum::response::{IntoResponse, Response};
use headers::Cookie;
use serde::Serialize;
use uchat_model::request::RequestResponse;

/// 使用 session 进行认证并执行传入的异步函数
pub async fn auth_with_session<F, Fut, T>(
    state: &AppState,
    cookies: &Cookie,
    f: F,
) -> Response
where
    T: Serialize,
    F: FnOnce(Arc<Request>, u32) -> Fut,
    Fut: std::future::Future<Output = RequestResponse<T>>,
{
    let session_id = match cookies.get("session_id") {
        Some(v) => v.to_string(),
        None => return RequestResponse::<()>::unauthorized().into_response(),
    };

    let request = state.request.clone();
    let user_id = match request.check_session(&session_id).await {
        Some(uid) => uid,
        None => return RequestResponse::<()>::unauthorized().into_response(),
    };

    f(request, user_id).await.into_response()
}