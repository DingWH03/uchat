use serde::{Deserialize, Serialize};
use uchat_model::SessionMessage;

#[derive(Clone, Debug, Serialize, Deserialize, PartialEq, Eq)]
pub enum ConnectionState {
    Connecting,
    Online,
    Reconnecting,
    AuthFailed,
    Disconnected,
}

#[derive(Clone, Debug, Serialize, Deserialize)]
pub enum ClientEvent {
    NewMessage {
        peer_id: u32,
        is_group: bool,
        message: SessionMessage,
    },
    ContactsUpdated,
    OnlineStatusChanged {
        user_id: u32,
        online: bool,
    },
    ConnectionStateChanged {
        state: ConnectionState,
    },
    SyncCompleted,
    ConversationRead {
        peer_id: u32,
        is_group: bool,
    },
}
