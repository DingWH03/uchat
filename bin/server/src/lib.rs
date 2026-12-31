//! Uchat server core library.
//!
//! Modules live here so binaries, integration tests and future tools can reuse
//! the server implementation; `src/main.rs` only wires process startup/logging.

pub mod api;
mod archive;
mod cache;
pub mod config;
mod db;
mod event_bus;
mod media_maintenance;
mod media_thumbnail;
pub mod metrics;
mod push;
#[cfg(feature = "redis-support")]
mod redis;
mod security;
pub mod server;
mod session;
mod storage;
mod utils;
