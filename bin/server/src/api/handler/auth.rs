use std::sync::Arc;

use crate::{api::request::Request, server::AppState};
use axum::response::{IntoResponse, Response};
use headers::Cookie;
use serde::Serialize;
use tokio::sync::Mutex;
use uchat_model::request::RequestResponse;

/// 使用 session 进行认证并执行传入的异步函数
/// # 参数
/// - `state`: 应用状态
/// - `cookies`: 请求中的 Cookie 提取器
/// - `f`: 认证成功后执行的异步函数，接受请求对象和用户 ID 作为参数
/// # 返回值
/// 返回函数 `f` 的响应结果，或认证失败的响应
pub async fn auth_with_session<F, Fut, T>(
    state: &AppState,
    cookies: &Cookie,
    f: F,
) -> Response
where
    T: Serialize,
    F: FnOnce(Arc<Mutex<Request>>, u32) -> Fut,
    Fut: std::future::Future<Output = RequestResponse<T>>,
{
    // 从 Cookie 中获取 session_id
    let session_id = match cookies.get("session_id") {
        Some(v) => v.to_string(),
        None => return RequestResponse::<()>::unauthorized().into_response(),
    };

    let request = state.request.clone();
    let req_guard = request.lock().await;

    // 验证 session_id 并获取用户 ID
    let user_id = match req_guard.check_session(&session_id).await {
        Some(uid) => uid,
        None => return RequestResponse::<()>::unauthorized().into_response(),
    };

    drop(req_guard); // 释放锁

    f(request, user_id).await.into_response() // 执行传入的函数并返回响应
}