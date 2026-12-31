use serde::{Deserialize, Serialize};
use uchat_model::{ReactionGroup, SessionMessage};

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
    MessageAck {
        client_id: u64,
        message_id: u64,
        timestamp: i64,
        peer_id: u32,
        is_group: bool,
    },
    MessageFailed {
        client_id: u64,
        error: String,
    },
    MessageUpdated {
        peer_id: u32,
        is_group: bool,
        message: SessionMessage,
    },
    Typing {
        peer_id: u32,
        is_group: bool,
        user_id: u32,
    },
    MediaUploadProgress {
        upload_id: u64,
        peer_id: u32,
        is_group: bool,
        sent: u64,
        total: u64,
    },
    MessageReactionsUpdated {
        message_id: u64,
        is_group: bool,
        reactions: Vec<ReactionGroup>,
    },
}
