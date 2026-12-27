use axum::{Extension, Json, response::IntoResponse};
use axum_extra::extract::TypedHeader;
use headers::Cookie;
use uchat_model::request::FriendRequest;

use crate::{api::handler::auth::auth_with_session, server::AppState};

pub async fn handle_get_friend_requests(
    Extension(state): Extension<AppState>,
    TypedHeader(cookies): TypedHeader<Cookie>,
) -> impl IntoResponse {
    auth_with_session(&state, &cookies, move |req, uid| async move {
        req.get_friend_requests(uid).await
    })
    .await
}

pub async fn handle_accept_friend_request(
    Extension(state): Extension<AppState>,
    TypedHeader(cookies): TypedHeader<Cookie>,
    Json(payload): Json<FriendRequest>,
) -> impl IntoResponse {
    auth_with_session(&state, &cookies, move |req, uid| async move {
        req.accept_friend_request(uid, payload.id).await
    })
    .await
}

pub async fn handle_reject_friend_request(
    Extension(state): Extension<AppState>,
    TypedHeader(cookies): TypedHeader<Cookie>,
    Json(payload): Json<FriendRequest>,
) -> impl IntoResponse {
    auth_with_session(&state, &cookies, move |req, uid| async move {
        req.reject_friend_request(uid, payload.id).await
    })
    .await
}

pub async fn handle_delete_friend(
    Extension(state): Extension<AppState>,
    TypedHeader(cookies): TypedHeader<Cookie>,
    Json(payload): Json<FriendRequest>,
) -> impl IntoResponse {
    auth_with_session(&state, &cookies, move |req, uid| async move {
        req.delete_friend(uid, payload.id).await
    })
    .await
}
