use crate::api::handler::request::push;
use axum::{Router, routing::post};

pub fn router() -> Router {
    Router::new().route(
        "/token",
        post(push::handle_register_push_token).delete(push::handle_unregister_push_token),
    )
}
