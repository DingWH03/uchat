use tokio::sync::broadcast;

use crate::api::ApiClient;
use crate::event::ClientEvent;
use crate::state::AppState;
use crate::storage::Storage;
use uchat_model::request::DEFAULT_AFTER_LIMIT;
use uchat_model::{IdMessagePair, SessionMessage};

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
        Self::sync_message_stream(api, storage, events, false).await?;
        Self::sync_message_stream(api, storage, events, true).await
    }

    async fn sync_message_stream(
        api: &ApiClient,
        storage: &Storage,
        events: &broadcast::Sender<ClientEvent>,
        is_group: bool,
    ) -> anyhow::Result<()> {
        let (ts_key, id_key) = if is_group {
            ("last_group_message_ts", "last_group_message_id")
        } else {
            ("last_message_ts", "last_message_id")
        };
        let mut cursor_ts = storage.get_sync_meta_i64(ts_key)?;
        let mut cursor_id = storage.get_sync_meta_i64(id_key)?.max(0) as u64;

        loop {
            let batch = if is_group {
                api.get_all_group_messages_after(cursor_ts, Some(cursor_id), DEFAULT_AFTER_LIMIT)
                    .await?
            } else {
                api.get_all_private_messages_after(cursor_ts, Some(cursor_id), DEFAULT_AFTER_LIMIT)
                    .await?
            };
            if batch.is_empty() {
                break;
            }
            let next_cursor = latest_pair_cursor(&batch, (cursor_ts, cursor_id));
            if next_cursor <= (cursor_ts, cursor_id) {
                // 防止服务端游标未推进导致死循环；交由下次同步重试。
                log::error!(
                    "sync cursor did not advance: is_group={} cursor=({}, {})",
                    is_group,
                    cursor_ts,
                    cursor_id
                );
                break;
            }
            storage.apply_sync_batch(is_group, &batch, ts_key, id_key, next_cursor)?;
            for pair in &batch {
                let _ = events.send(ClientEvent::NewMessage {
                    peer_id: pair.id,
                    is_group,
                    message: pair.message.clone(),
                });
            }
            cursor_ts = next_cursor.0;
            cursor_id = next_cursor.1;
            if batch.len() < DEFAULT_AFTER_LIMIT as usize {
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
        let (mut cursor_ts, mut cursor_id) = storage.get_latest_message_cursor(peer_id, is_group)?;
        loop {
            let batch = if is_group {
                api.get_group_messages_after(
                    peer_id,
                    cursor_ts,
                    Some(cursor_id),
                    DEFAULT_AFTER_LIMIT,
                )
                .await?
            } else {
                api.get_private_messages_after(
                    peer_id,
                    cursor_ts,
                    Some(cursor_id),
                    DEFAULT_AFTER_LIMIT,
                )
                .await?
            };
            if batch.is_empty() {
                break;
            }
            let next_cursor = batch
                .iter()
                .map(|m| (m.timestamp, m.message_id))
                .max()
                .unwrap_or((cursor_ts, cursor_id));
            if next_cursor <= (cursor_ts, cursor_id) {
                break;
            }
            storage.upsert_messages(peer_id, is_group, &batch)?;
            for msg in &batch {
                let _ = events.send(ClientEvent::NewMessage {
                    peer_id,
                    is_group,
                    message: msg.clone(),
                });
            }
            cursor_ts = next_cursor.0;
            cursor_id = next_cursor.1;
            if batch.len() < DEFAULT_AFTER_LIMIT as usize {
                break;
            }
        }

        storage.mark_conversation_read(peer_id, is_group)?;
        let _ = events.send(ClientEvent::ConversationRead { peer_id, is_group });

        Ok(storage.query_messages(peer_id, is_group, None, None, 50)?)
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

fn latest_pair_cursor(pairs: &[IdMessagePair], fallback: (i64, u64)) -> (i64, u64) {
    pairs
        .iter()
        .map(|p| (p.message.timestamp, p.message.message_id))
        .max()
        .unwrap_or(fallback)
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

#[cfg(test)]
mod tests {
    use super::latest_pair_cursor;
    use uchat_model::{IdMessagePair, MessageType, SessionMessage};

    fn pair(peer_id: u32, id: u64, ts: i64) -> IdMessagePair {
        IdMessagePair {
            id: peer_id,
            message: SessionMessage {
                message_id: id,
                message_type: MessageType::Text,
                sender_id: 1,
                message: "x".to_string(),
                timestamp: ts,
            },
        }
    }

    #[test]
    fn cursor_uses_timestamp_then_message_id() {
        let batch = vec![pair(1, 5, 100), pair(2, 2, 101), pair(1, 3, 100)];
        assert_eq!(latest_pair_cursor(&batch, (0, 0)), (101, 2));
        assert_eq!(latest_pair_cursor(&[], (7, 8)), (7, 8));
    }
}
