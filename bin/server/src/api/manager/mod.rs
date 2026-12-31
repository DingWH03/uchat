pub mod audit;
pub mod message;
pub mod push;
pub mod session;
pub mod user;
use crate::db::DB;
use crate::session::{SessionConfig, SessionManagerTrait};
use std::sync::Arc;

pub struct Manager {
    db: Arc<dyn DB>,
    sessions: Arc<dyn SessionManagerTrait<Config = SessionConfig>>,
}

impl Manager {
    pub fn new(
        db: Arc<dyn DB>,
        sessions: Arc<dyn SessionManagerTrait<Config = SessionConfig>>,
    ) -> Self {
        Self { db, sessions }
    }
}
