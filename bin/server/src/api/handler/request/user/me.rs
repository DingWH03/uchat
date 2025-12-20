use crate::api::handler::auth::auth_with_session;
use crate::server::AppState;
use axum::Extension;
use axum::Json;
use axum::response::IntoResponse;
use axum_extra::TypedHeader;
use headers::Cookie;
use log::debug;
use uchat_model::{
    Empty, UserDetailedInfo,
    request::{PatchUserRequest, RequestResponse, UpdateUserRequest},
};

/// 获取个人信息
#[utoipa::path(
    get,
    path = "/user/me",
    responses(
        (status = 200, description = "获取个人信息", body = RequestResponse<UserDetailedInfo>),
        (status = 401, description = "认证失败", body = RequestResponse<Empty>)
    ),
    tag = "request/user"
)]
pub async fn handle_get_me(
    Extension(state): Extension<AppState>,
    TypedHeader(cookies): TypedHeader<Cookie>,
) -> impl IntoResponse {
    debug!("处理获取个人信息请求");
    auth_with_session(&state, &cookies, move | req, uid | async move {
        let req = req.lock().await;
        req.get_userinfo(uid).await
    }).await
}

/// 完整更新个人资料
#[utoipa::path(
    put,
    path = "/user/me",
    request_body = UpdateUserRequest,
    responses(
        (status = 200, description = "完整更新个人资料", body = RequestResponse<Empty>),
        (status = 401, description = "认证失败", body = RequestResponse<Empty>)
    ),
    tag = "request/user"
)]
pub async fn handle_put_me(
    Extension(state): Extension<AppState>,
    TypedHeader(cookies): TypedHeader<Cookie>,
    Json(payload): Json<UpdateUserRequest>,
) -> impl IntoResponse {
    debug!("处理完整更新个人信息请求{:?}", payload);
    auth_with_session(&state, &cookies, move | req, uid | async move {
        let req = req.lock().await;
        req.update_user_info_full(uid, payload).await
    }).await
}

/// 部分修改个人资料
#[utoipa::path(
    patch,
    path = "/user/me",
    request_body = PatchUserRequest,
    responses(
        (status = 200, description = "部分修改个人资料", body = RequestResponse<Empty>),
        (status = 401, description = "认证失败", body = RequestResponse<Empty>)
    ),
    tag = "request/user"
)]
pub async fn handle_patch_me(
    Extension(state): Extension<AppState>,
    TypedHeader(cookies): TypedHeader<Cookie>,
    Json(payload): Json<PatchUserRequest>,
) -> impl IntoResponse {
    debug!("处理部分更新个人信息请求{:?}", payload);
    auth_with_session(&state, &cookies, move | req, uid | async move {
        let req = req.lock().await;
        req.update_user_info_partial(uid, payload).await
    }).await
}

/// 删除自己账号
#[utoipa::path(
    delete,
    path = "/user/me",
    responses(
        (status = 200, description = "删除自己的账号(依据session_id)", body = RequestResponse<Empty>),
        (status = 401, description = "认证失败", body = RequestResponse<Empty>)
    ),
    tag = "request/user"
)]
pub async fn handle_delete_me(
    Extension(state): Extension<AppState>,
    TypedHeader(cookies): TypedHeader<Cookie>,
) -> impl IntoResponse {
    debug!("处理删除用户账号请求");
    auth_with_session(&state, &cookies, move | request_lock, uid | async move {
        let request_lock = request_lock.lock().await;
         request_lock.delete_user(uid).await
    }).await
}
