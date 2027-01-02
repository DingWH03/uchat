use crate::api::handler;
use axum::{
    Router,
    routing::{get, post},
};

pub fn router() -> Router {
    Router::new()
        .route(
            "/add",
            post(handler::request::friend::add_friend::handle_add_friend),
        )
        .route(
            "/list",
            get(handler::request::friend::list_friend::handle_list_friend),
        )
        .route(
            "/listv2",
            get(handler::request::friend::list_friend::handle_list_friend_with_status),
        )
        .route(
            "/info",
            get(handler::request::friend::info_friend::handle_info_friend),
        )
        .route(
            "/status",
            post(handler::request::friend::status_friend::handle_get_status_by_userid),
        )
        .route(
            "/requests",
            get(handler::request::friend::manage::handle_get_friend_requests),
        )
        .route(
            "/requests/overview",
            get(handler::request::friend::manage::handle_get_friend_requests_overview),
        )
        .route(
            "/request/accept",
            post(handler::request::friend::manage::handle_accept_friend_request),
        )
        .route(
            "/request/reject",
            post(handler::request::friend::manage::handle_reject_friend_request),
        )
        .route(
            "/remove",
            post(handler::request::friend::manage::handle_delete_friend),
        )
}
