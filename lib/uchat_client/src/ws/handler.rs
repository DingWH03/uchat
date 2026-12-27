use tokio::sync::broadcast;
use uchat_model::{
    event::content::public::{PublicEvent, PublicEventContent, PublicLoginStatus},
    message::ServerMessage,
    MessageType, SessionMessage,
};
use uchat_model::frame::FrameCodec;

use crate::event::ClientEvent;
use crate::storage::Storage;

pub struct WsContext {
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
                let increment_unread = sender != ctx.my_user_id;
                let session = SessionMessage {
                    message_id,
                    message_type: MessageType::Text,
                    sender_id: sender,
                    message,
                    timestamp,
                };
                if let Err(e) = ctx.storage.upsert_messages(peer_id, false, &[session.clone()]).await {
                    log::error!("ws save private message failed: {}", e);
                }
                if increment_unread {
                    let _ = ctx.storage.increment_unread(peer_id, false).await;
                }
                let _ = ctx.events.send(ClientEvent::NewMessage {
                    peer_id,
                    is_group: false,
                    message: session,
                });
            }
            ServerMessage::SendGroupMessage {
                message_id,
                sender,
                group_id,
                message,
                timestamp,
            } => {
                let increment_unread = sender != ctx.my_user_id;
                let session = SessionMessage {
                    message_id,
                    message_type: MessageType::Text,
                    sender_id: sender,
                    message,
                    timestamp,
                };
                if let Err(e) = ctx
                    .storage
                    .upsert_messages(group_id, true, &[session.clone()])
                    .await
                {
                    log::error!("ws save group message failed: {}", e);
                }
                if increment_unread {
                    let _ = ctx.storage.increment_unread(group_id, true).await;
                }
                let _ = ctx.events.send(ClientEvent::NewMessage {
                    peer_id: group_id,
                    is_group: true,
                    message: session,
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

async fn handle_public_event(event: &PublicEvent, ctx: &WsContext) {
    use uchat_model::event::ActorKind;
    match &event.event_name {
        PublicEventContent::LoginIn { status, .. } => {
            if *status == PublicLoginStatus::Success && event.actor == ActorKind::User {
                if let Some(user_id) = event.actor_user_id {
                    if user_id != ctx.my_user_id {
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
                if let Some(user_id) = event.actor_user_id {
                    if user_id != ctx.my_user_id {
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
