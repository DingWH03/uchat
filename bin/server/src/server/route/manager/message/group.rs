use crate::api::handler::manager::message::group;
use axum::{
    Router,
    routing::{delete, get},
};

pub fn router() -> Router {
    Router::new()
        .route(
            "/recent",
            get(group::handle_manager_get_recent_group_messages),
        )
        .route(
            "/",
            delete(group::handle_manager_delete_group_message)
                .get(group::handle_manager_get_group_message),
        )
}
