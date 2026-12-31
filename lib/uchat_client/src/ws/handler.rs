use crate::state::AppState;
use std::sync::Arc;
use tokio::sync::{Mutex, broadcast};
use uchat_model::frame::FrameCodec;
use uchat_model::{
    MessageType, SessionMessage,
    event::content::public::{PublicEvent, PublicEventContent, PublicLoginStatus},
    message::ServerMessage,
};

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
                reply_to_message_id,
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
                        reply_to_message_id,
                        mentions: Vec::new(),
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
                reply_to_message_id,
                mentions,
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
                        reply_to_message_id,
                        mentions,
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
                        reply_to_message_id: None,
                        mentions: Vec::new(),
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
                        reply_to_message_id: None,
                        mentions: Vec::new(),
                    },
                )
                .await;
            }
            ServerMessage::Ack {
                client_id,
                message_id,
                timestamp,
                peer_id,
                is_group,
            } => {
                if let Err(e) = ctx.storage.remove_outbox(client_id).await {
                    log::warn!("remove outbox after ack failed: {}", e);
                }
                let _ = ctx.events.send(ClientEvent::MessageAck {
                    client_id,
                    message_id,
                    timestamp,
                    peer_id,
                    is_group,
                });
            }
            ServerMessage::Error {
                client_id,
                code,
                message,
            } => {
                if client_id != 0 {
                    let _ = ctx.storage.remove_outbox(client_id).await;
                }
                log::warn!(
                    "server message error client_id={} code={} message={}",
                    client_id,
                    code,
                    message
                );
                let _ = ctx.events.send(ClientEvent::MessageFailed {
                    client_id,
                    error: format!("{code}: {message}"),
                });
            }
            ServerMessage::MessageUpdated {
                message_id,
                sender,
                peer_id,
                is_group,
                message,
                timestamp: _,
            } => {
                let conv_peer = if is_group || sender == ctx.my_user_id {
                    peer_id
                } else {
                    sender
                };
                match ctx
                    .storage
                    .update_message_content(conv_peer, is_group, message_id, &message)
                    .await
                {
                    Ok(Some(updated)) => {
                        let _ = ctx.events.send(ClientEvent::MessageUpdated {
                            peer_id: conv_peer,
                            is_group,
                            message: updated,
                        });
                    }
                    Ok(None) => {
                        log::debug!("message updated but not found locally: {}", message_id);
                    }
                    Err(e) => log::warn!("update local message failed: {}", e),
                }
            }
            ServerMessage::Typing {
                user_id,
                peer_id,
                is_group,
            } => {
                if user_id != ctx.my_user_id {
                    let conv_peer = if is_group { peer_id } else { user_id };
                    let _ = ctx.events.send(ClientEvent::Typing {
                        peer_id: conv_peer,
                        is_group,
                        user_id,
                    });
                }
            }
            ServerMessage::MessageReactionsUpdated {
                message_id,
                is_group,
                reactions,
            } => {
                if let Err(e) = ctx
                    .storage
                    .replace_message_reactions(message_id, is_group, &reactions)
                    .await
                {
                    log::warn!("store message reactions failed: {}", e);
                }
                let _ = ctx.events.send(ClientEvent::MessageReactionsUpdated {
                    message_id,
                    is_group,
                    reactions,
                });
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
                if let Some(user_id) = event.actor_user_id
                    && user_id != ctx.my_user_id
                {
                    let changed = ctx.state.lock().await.set_online(user_id, true);
                    if changed {
                        let _ = ctx.events.send(ClientEvent::OnlineStatusChanged {
                            user_id,
                            online: true,
                        });
                    }
                }
                let _ = ctx.events.send(ClientEvent::ContactsUpdated);
            }
        }
        PublicEventContent::LoginOut => {
            if event.actor == ActorKind::User {
                if let Some(user_id) = event.actor_user_id
                    && user_id != ctx.my_user_id
                {
                    let changed = ctx.state.lock().await.set_online(user_id, false);
                    if changed {
                        let _ = ctx.events.send(ClientEvent::OnlineStatusChanged {
                            user_id,
                            online: false,
                        });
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
