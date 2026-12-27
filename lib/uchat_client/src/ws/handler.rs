use std::sync::Arc;
use tokio::sync::{broadcast, Mutex};
use crate::state::AppState;
use uchat_model::{
    event::content::public::{PublicEvent, PublicEventContent, PublicLoginStatus},
    message::ServerMessage,
    MessageType, SessionMessage,
};
use uchat_model::frame::FrameCodec;

use crate::event::ClientEvent;
use crate::storage::Storage;

pub struct WsContext {
    pub state: Arc<Mutex<AppState>>,
    pub storage: Storage,
    pub events: broadcast::Sender<ClientEvent>,
    pub my_user_id: u32,
}

pub async fn handle_binary_message(data: &[u8], ctx: &WsContext) {
    match ServerMessage::from_frame(data) {
        Ok(msg) => match msg {
            ServerMessage::SendMessage {
                message_id,
                sender,
                receiver,
                message,
                timestamp,
            } => {
                let peer_id = if sender == ctx.my_user_id {
                    receiver
                } else {
                    sender
                };
                save_incoming_message(
                    ctx,
                    peer_id,
                    false,
                    SessionMessage {
                        message_id,
                        message_type: MessageType::Text,
                        sender_id: sender,
                        message,
                        timestamp,
                    },
                )
                .await;
            }
            ServerMessage::SendGroupMessage {
                message_id,
                sender,
                group_id,
                message,
                timestamp,
            } => {
                save_incoming_message(
                    ctx,
                    group_id,
                    true,
                    SessionMessage {
                        message_id,
                        message_type: MessageType::Text,
                        sender_id: sender,
                        message,
                        timestamp,
                    },
                )
                .await;
            }
            ServerMessage::MediaMessage {
                message_id,
                sender,
                receiver,
                message_type,
                message,
                timestamp,
            } => {
                let peer_id = if sender == ctx.my_user_id {
                    receiver
                } else {
                    sender
                };
                save_incoming_message(
                    ctx,
                    peer_id,
                    false,
                    SessionMessage {
                        message_id,
                        message_type,
                        sender_id: sender,
                        message,
                        timestamp,
                    },
                )
                .await;
            }
            ServerMessage::GroupMediaMessage {
                message_id,
                sender,
                group_id,
                message_type,
                message,
                timestamp,
            } => {
                save_incoming_message(
                    ctx,
                    group_id,
                    true,
                    SessionMessage {
                        message_id,
                        message_type,
                        sender_id: sender,
                        message,
                        timestamp,
                    },
                )
                .await;
            }
            ServerMessage::Event(event) => {
                handle_public_event(&event, ctx).await;
            }
        },
        Err(e) => {
            log::error!("failed to decode server message: {}", e);
        }
    }
}

async fn save_incoming_message(
    ctx: &WsContext,
    peer_id: u32,
    is_group: bool,
    session: SessionMessage,
) {
    let increment_unread = session.sender_id != ctx.my_user_id;
    if let Err(e) = ctx
        .storage
        .upsert_messages(peer_id, is_group, std::slice::from_ref(&session))
        .await
    {
        log::error!(
            "ws save {} message failed: {}",
            if is_group { "group" } else { "private" },
            e
        );
    }
    if increment_unread {
        let _ = ctx.storage.increment_unread(peer_id, is_group).await;
    }
    let _ = ctx.events.send(ClientEvent::NewMessage {
        peer_id,
        is_group,
        message: session,
    });
}

async fn handle_public_event(event: &PublicEvent, ctx: &WsContext) {
    use uchat_model::event::ActorKind;
    match &event.event_name {
        PublicEventContent::LoginIn { status, .. } => {
            if *status == PublicLoginStatus::Success && event.actor == ActorKind::User {
                if let Some(user_id) = event.actor_user_id {
                    if user_id != ctx.my_user_id {
                        let changed = ctx.state.lock().await.set_online(user_id, true);
                        if changed {
                            let _ = ctx.events.send(ClientEvent::OnlineStatusChanged {
                                user_id,
                                online: true,
                            });
                        }
                    }
                }
                let _ = ctx.events.send(ClientEvent::ContactsUpdated);
            }
        }
        PublicEventContent::LoginOut => {
            if event.actor == ActorKind::User {
                if let Some(user_id) = event.actor_user_id {
                    if user_id != ctx.my_user_id {
                        let changed = ctx.state.lock().await.set_online(user_id, false);
                        if changed {
                            let _ = ctx.events.send(ClientEvent::OnlineStatusChanged {
                                user_id,
                                online: false,
                            });
                        }
                    }
                }
                let _ = ctx.events.send(ClientEvent::ContactsUpdated);
            }
        }
        PublicEventContent::UpdateProfile { .. } => {
            let _ = ctx.events.send(ClientEvent::ContactsUpdated);
        }
        PublicEventContent::NoContent => {}
    }
}
