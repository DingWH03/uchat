mod group;
mod user;

use axum::{
    Router,
    routing::{get, post},
};

pub fn router() -> Router {
    Router::new()
        .route(
            "/media",
            post(crate::api::handler::request::message::media::handle_send_media),
        )
        .route(
            "/read",
            get(crate::api::handler::request::message::read::handle_get_read)
                .post(crate::api::handler::request::message::read::handle_mark_read),
        )
        .nest("/group", group::router())
        .nest("/user", user::router())
}
