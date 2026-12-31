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
            "/media/ticket",
            post(crate::api::handler::request::message::media::handle_media_ticket),
        )
        .route(
            "/media/commit",
            post(crate::api::handler::request::message::media::handle_media_commit),
        )
        .route(
            "/changes",
            get(crate::api::handler::request::message::read::handle_get_message_changes),
        )
        .route(
            "/read",
            get(crate::api::handler::request::message::read::handle_get_read)
                .post(crate::api::handler::request::message::read::handle_mark_read),
        )
        .route(
            "/reaction",
            get(crate::api::handler::request::message::interactions::handle_get_reactions)
                .post(crate::api::handler::request::message::interactions::handle_set_reaction),
        )
        .route(
            "/reactions",
            get(crate::api::handler::request::message::interactions::handle_list_conversation_reactions),
        )
        .route(
            "/favorite",
            post(crate::api::handler::request::message::interactions::handle_set_favorite),
        )
        .route(
            "/favorites",
            get(crate::api::handler::request::message::interactions::handle_list_favorites),
        )
        .route(
            "/pin",
            post(crate::api::handler::request::message::interactions::handle_set_pin),
        )
        .route(
            "/pins",
            get(crate::api::handler::request::message::interactions::handle_list_pins),
        )
        .route(
            "/forward",
            post(crate::api::handler::request::message::interactions::handle_forward_messages),
        )
        .route(
            "/search",
            get(crate::api::handler::request::message::interactions::handle_search_conversation),
        )
        .route(
            "/search/global",
            get(crate::api::handler::request::message::interactions::handle_search_global_messages),
        )
        .route(
            "/export",
            get(crate::api::handler::request::message::interactions::handle_export_messages),
        )
        .route(
            "/mute",
            get(crate::api::handler::request::notification::handle_get_conversation_mute)
                .post(crate::api::handler::request::notification::handle_set_conversation_mute),
        )
        .nest("/group", group::router())
        .nest("/user", user::router())
}
