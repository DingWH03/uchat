mod message;
mod online;
mod user;
use crate::api::handler;
use axum::{Router, routing::get};

pub fn router() -> Router {
    Router::new()
        .route(
            "/",
            get(handler::manager::dashboard::handle_admin_dashboard),
        )
        .nest("/user", user::router())
        .nest("/online", online::router())
        .nest("/message", message::router())
        .route(
            "/audit-logs",
            get(crate::api::handler::manager::audit::handle_list_audit_logs),
        )
        .route(
            "/push/dead-letters",
            get(crate::api::handler::manager::push::handle_list_dead_letters)
                .delete(crate::api::handler::manager::push::handle_delete_dead_letter),
        )
        .route(
            "/push/dead-letters/retry",
            axum::routing::post(crate::api::handler::manager::push::handle_retry_dead_letter),
        )
}
