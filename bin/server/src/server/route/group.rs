use crate::api::handler;
use axum::{
    Router,
    routing::{get, post},
};

pub fn router() -> Router {
    Router::new()
        .route(
            "/list",
            get(handler::request::group::list_group::handle_list_group),
        )
        .route(
            "/info",
            get(handler::request::group::info_group::handle_info_group)
                .patch(handler::request::group::manage::handle_update_group_name),
        )
        .route(
            "/new",
            post(handler::request::group::creat_group::handle_creat_group),
        )
        .route(
            "/join",
            post(handler::request::group::join_group::handle_join_group),
        )
        .route(
            "/join/requests",
            get(handler::request::group::manage::handle_group_join_requests),
        )
        .route(
            "/join/review",
            post(handler::request::group::manage::handle_review_group_join_request),
        )
        .route(
            "/leave",
            post(handler::request::group::leave_group::handle_leave_group),
        )
        .route(
            "/members",
            get(handler::request::group::members_group::handle_members_group),
        )
        .route(
            "/members/detail",
            get(handler::request::group::manage::handle_group_members_detail),
        )
        .route(
            "/member/remove",
            post(handler::request::group::manage::handle_remove_group_member),
        )
        .route(
            "/role",
            post(handler::request::group::manage::handle_set_group_role),
        )
        .route(
            "/announcement",
            axum::routing::patch(handler::request::group::manage::handle_update_group_announcement),
        )
}
