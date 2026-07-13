use serde::{Deserialize, Serialize};
use uchat_model::SessionMessage;

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct ChatHistory {
    pub peer_id: u32,
    pub is_group: bool,
    pub messages: Vec<SessionMessage>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct UnreadCount {
    pub peer_id: u32,
    pub is_group: bool,
    pub count: u32,
}
