use tokio::sync::broadcast;

use crate::api::ApiClient;
use crate::event::ClientEvent;
use crate::state::AppState;
use crate::storage::Storage;
use uchat_model::{IdMessagePair, SessionMessage};

const DEFAULT_LIMIT: u32 = 500;

pub struct SyncService;

impl SyncService {
    pub async fn sync_all(
        api: &ApiClient,
        storage: &Storage,
        state: &mut AppState,
        events: &broadcast::Sender<ClientEvent>,
    ) -> anyhow::Result<()> {
        Self::sync_contacts(api, storage, state, events).await?;
        Self::sync_messages(api, storage, events).await?;
        Self::cache_avatars(api, storage).await;
        let _ = events.send(ClientEvent::SyncCompleted);
        Ok(())
    }

    pub async fn sync_contacts(
        api: &ApiClient,
        storage: &Storage,
        state: &mut AppState,
        events: &broadcast::Sender<ClientEvent>,
    ) -> anyhow::Result<()> {
        let remote_ts = api.get_contact_timestamps().await?;
        let local_friends_ts = storage.get_sync_meta_i64("friends_updated_at")?;
        let local_groups_ts = storage.get_sync_meta_i64("groups_updated_at")?;

        if remote_ts.friends_updated_at != local_friends_ts
            || remote_ts.groups_updated_at != local_groups_ts
            || state.contacts.is_none()
        {
            let contacts = api.get_contact_list().await?;
            storage.upsert_contacts(&contacts)?;
            storage.set_sync_meta_i64("friends_updated_at", remote_ts.friends_updated_at)?;
            storage.set_sync_meta_i64("groups_updated_at", remote_ts.groups_updated_at)?;
            state.update_contacts(contacts);
            let _ = events.send(ClientEvent::ContactsUpdated);
        }
        Ok(())
    }

    pub async fn sync_messages(
        api: &ApiClient,
        storage: &Storage,
        events: &broadcast::Sender<ClientEvent>,
    ) -> anyhow::Result<()> {
        let mut cursor = storage.get_sync_meta_i64("last_message_ts")?;

        loop {
            let batch = api
                .get_all_private_messages_after(cursor, DEFAULT_LIMIT)
                .await?;
            if batch.is_empty() {
                break;
            }
            Self::apply_id_message_pairs(storage, &batch, false, events)?;
            cursor = batch
                .iter()
                .map(|p| p.message.timestamp)
                .max()
                .unwrap_or(cursor);
            storage.set_sync_meta_i64("last_message_ts", cursor)?;
            if batch.len() < DEFAULT_LIMIT as usize {
                break;
            }
        }

        cursor = storage.get_sync_meta_i64("last_group_message_ts")?;
        loop {
            let batch = api
                .get_all_group_messages_after(cursor, DEFAULT_LIMIT)
                .await?;
            if batch.is_empty() {
                break;
            }
            Self::apply_id_message_pairs(storage, &batch, true, events)?;
            cursor = batch
                .iter()
                .map(|p| p.message.timestamp)
                .max()
                .unwrap_or(cursor);
            storage.set_sync_meta_i64("last_group_message_ts", cursor)?;
            if batch.len() < DEFAULT_LIMIT as usize {
                break;
            }
        }
        Ok(())
    }

    pub async fn open_conversation(
        api: &ApiClient,
        storage: &Storage,
        peer_id: u32,
        is_group: bool,
        events: &broadcast::Sender<ClientEvent>,
    ) -> anyhow::Result<Vec<SessionMessage>> {
        storage.mark_conversation_read(peer_id, is_group)?;
        let _ = events.send(ClientEvent::ConversationRead { peer_id, is_group });

        let local_ts = storage.get_latest_message_ts(peer_id, is_group)?;

        let remote = if is_group {
            api.get_group_messages_after(peer_id, local_ts, DEFAULT_LIMIT)
                .await?
        } else {
            api.get_private_messages_after(peer_id, local_ts, DEFAULT_LIMIT)
                .await?
        };

        if !remote.is_empty() {
            storage.upsert_messages(peer_id, is_group, &remote)?;
            for msg in &remote {
                let _ = events.send(ClientEvent::NewMessage {
                    peer_id,
                    is_group,
                    message: msg.clone(),
                });
            }
        }

        Ok(storage.query_messages(peer_id, is_group, None, 50)?)
    }

    fn apply_id_message_pairs(
        storage: &Storage,
        pairs: &[IdMessagePair],
        is_group: bool,
        events: &broadcast::Sender<ClientEvent>,
    ) -> anyhow::Result<()> {
        let mut by_peer: std::collections::HashMap<u32, Vec<SessionMessage>> =
            std::collections::HashMap::new();
        for pair in pairs {
            by_peer
                .entry(pair.id)
                .or_default()
                .push(pair.message.clone());
        }
        for (peer_id, messages) in by_peer {
            storage.upsert_messages(peer_id, is_group, &messages)?;
            if let Some(last) = messages.last() {
                let _ = events.send(ClientEvent::NewMessage {
                    peer_id,
                    is_group,
                    message: last.clone(),
                });
            }
        }
        Ok(())
    }

    async fn cache_avatars(api: &ApiClient, storage: &Storage) {
        let contacts = match storage.load_contacts() {
            Ok(c) => c,
            Err(_) => return,
        };
        for friend in contacts.friends {
            if friend.avatar_url.is_empty() {
                continue;
            }
            if storage
                .get_avatar_local_path(friend.user_id)
                .ok()
                .flatten()
                .is_some()
            {
                continue;
            }
            if let Ok(resp) = api.client().get(&friend.avatar_url).send().await {
                if resp.status().is_success() {
                    if let Ok(bytes) = resp.bytes().await {
                        let ext = avatar_ext(&friend.avatar_url);
                        let _ = storage.save_avatar(friend.user_id, &bytes, ext);
                    }
                }
            }
        }
    }
}

fn avatar_ext(url: &str) -> &str {
    if url.ends_with(".png") {
        "png"
    } else if url.ends_with(".gif") {
        "gif"
    } else if url.ends_with(".webp") {
        "webp"
    } else {
        "jpg"
    }
}
