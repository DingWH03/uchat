use std::path::Path;
use std::sync::Arc;

use futures_util::stream::{self, StreamExt};
use tokio::sync::{Mutex, broadcast};

use crate::api::ApiClient;
use crate::avatar;
use crate::event::ClientEvent;
use crate::state::AppState;
use crate::storage::Storage;
use uchat_model::request::DEFAULT_AFTER_LIMIT;
use uchat_model::{ContactList, IdMessagePair, SessionMessage, UserDetailedInfo};

pub struct SyncService;

impl SyncService {
    pub async fn sync_all(
        api: &ApiClient,
        storage: &Storage,
        state: &Arc<Mutex<AppState>>,
        events: &broadcast::Sender<ClientEvent>,
    ) -> anyhow::Result<()> {
        if let Some(contacts) = Self::sync_contacts(api, storage, events).await? {
            state.lock().await.update_contacts(contacts);
        }
        Self::sync_messages(api, storage, events).await?;
        Self::sync_message_changes(api, storage, events).await?;
        Self::sync_presence(api, state, events).await;
        let self_info = state.lock().await.user_info.clone();
        Self::cache_avatars(api, storage, self_info.as_ref(), events).await;
        let _ = events.send(ClientEvent::SyncCompleted);
        Ok(())
    }

    /// 返回 Some(contacts) 仅当服务端更新时间戳变化并重新拉取成功。
    pub async fn sync_contacts(
        api: &ApiClient,
        storage: &Storage,
        events: &broadcast::Sender<ClientEvent>,
    ) -> anyhow::Result<Option<ContactList>> {
        let remote_ts = api.get_contact_timestamps().await?;
        let local_friends_ts = storage.get_sync_meta_i64("friends_updated_at").await?;
        let local_groups_ts = storage.get_sync_meta_i64("groups_updated_at").await?;

        if remote_ts.friends_updated_at != local_friends_ts
            || remote_ts.groups_updated_at != local_groups_ts
        {
            let contacts = api.get_contact_list().await?;
            storage.upsert_contacts(&contacts).await?;
            storage
                .set_sync_meta_i64("friends_updated_at", remote_ts.friends_updated_at)
                .await?;
            storage
                .set_sync_meta_i64("groups_updated_at", remote_ts.groups_updated_at)
                .await?;
            let _ = events.send(ClientEvent::ContactsUpdated);
            return Ok(Some(contacts));
        }
        Ok(None)
    }

    /// 同步编辑/撤回等消息变更，补偿离线期间错过的 MessageUpdated 事件。
    async fn sync_message_changes(
        api: &ApiClient,
        storage: &Storage,
        events: &broadcast::Sender<ClientEvent>,
    ) -> anyhow::Result<()> {
        let mut cursor_ts = storage.get_sync_meta_i64("last_message_change_ts").await?;
        let mut cursor_id = storage
            .get_sync_meta_i64("last_message_change_id")
            .await?
            .max(0) as u64;
        let mut cursor_group = storage
            .get_sync_meta("last_message_change_group")
            .await?
            .as_deref()
            == Some("1");
        loop {
            let changes = api
                .get_message_changes(cursor_ts, cursor_id, cursor_group, DEFAULT_AFTER_LIMIT)
                .await?;
            if changes.is_empty() {
                break;
            }
            let next = changes
                .iter()
                .map(|c| (c.updated_at, c.message.message_id, c.is_group))
                .max()
                .unwrap_or((cursor_ts, cursor_id, cursor_group));
            if next <= (cursor_ts, cursor_id, cursor_group) {
                log::error!("message change cursor did not advance");
                break;
            }
            storage.apply_message_changes(&changes, next).await?;
            for change in &changes {
                let _ = events.send(ClientEvent::MessageUpdated {
                    peer_id: change.peer_id,
                    is_group: change.is_group,
                    message: change.message.clone(),
                });
            }
            cursor_ts = next.0;
            cursor_id = next.1;
            cursor_group = next.2;
            if changes.len() < DEFAULT_AFTER_LIMIT as usize {
                break;
            }
        }
        Ok(())
    }

    /// 重连/同步后拉取好友在线状态快照，补偿可能遗漏的在线状态事件。
    async fn sync_presence(
        api: &ApiClient,
        state: &Arc<Mutex<AppState>>,
        events: &broadcast::Sender<ClientEvent>,
    ) {
        let friends = match api.list_friends_with_status().await {
            Ok(list) => list,
            Err(e) => {
                log::debug!("sync presence skipped: {}", e);
                return;
            }
        };
        let mut changed = Vec::new();
        {
            let mut guard = state.lock().await;
            for friend in friends {
                if guard.set_online(friend.base.user_id, friend.online) {
                    changed.push((friend.base.user_id, friend.online));
                }
            }
        }
        for (user_id, online) in changed {
            let _ = events.send(ClientEvent::OnlineStatusChanged { user_id, online });
        }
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
        let mut cursor_ts = storage.get_sync_meta_i64(ts_key).await?;
        let mut cursor_id = storage.get_sync_meta_i64(id_key).await?.max(0) as u64;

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
            storage
                .apply_sync_batch(is_group, &batch, ts_key, id_key, next_cursor)
                .await?;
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
        let (mut cursor_ts, mut cursor_id) =
            storage.get_latest_message_cursor(peer_id, is_group).await?;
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
            storage.upsert_messages(peer_id, is_group, &batch).await?;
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

        storage.mark_conversation_read(peer_id, is_group).await?;
        if let Ok((last_ts, last_id)) = storage.get_latest_message_cursor(peer_id, is_group).await
            && last_id > 0
            && let Err(e) = api
                .mark_conversation_read(peer_id, is_group, last_id, last_ts)
                .await
        {
            log::debug!("report read cursor failed: {}", e);
        }
        let _ = events.send(ClientEvent::ConversationRead { peer_id, is_group });

        storage
            .query_messages(peer_id, is_group, None, None, 50)
            .await
    }

    async fn cache_avatars(
        api: &ApiClient,
        storage: &Storage,
        self_info: Option<&UserDetailedInfo>,
        events: &broadcast::Sender<ClientEvent>,
    ) {
        let contacts = match storage.load_contacts().await {
            Ok(c) => c,
            Err(_) => return,
        };
        let mut targets: Vec<(u32, String)> = contacts
            .friends
            .into_iter()
            .filter(|f| !f.avatar_url.is_empty())
            .map(|f| (f.user_id, f.avatar_url))
            .collect();
        if let Some(info) = self_info
            && let Some(url) = info.avatar_url.as_ref().filter(|u| !u.is_empty())
        {
            targets.push((info.user_id, url.clone()));
        }
        if targets.is_empty() {
            return;
        }

        let client = api.client().clone();
        let base = api.base_url().to_string();
        let any_downloaded = stream::iter(targets)
            .map(|(user_id, url)| {
                let client = client.clone();
                let base = base.clone();
                let storage = storage.clone_handle();
                async move {
                    if let Ok(Some(path)) = storage.get_avatar_local_path(user_id).await
                        && Path::new(&path).exists()
                    {
                        return false;
                    }
                    match avatar::fetch_avatar(&client, &url, &base).await {
                        Ok((bytes, ext)) => match storage.save_avatar(user_id, &bytes, ext).await {
                            Ok(_) => true,
                            Err(e) => {
                                log::warn!("save avatar for user {} failed: {}", user_id, e);
                                false
                            }
                        },
                        Err(e) => {
                            log::debug!("skip avatar for user {}: {}", user_id, e);
                            false
                        }
                    }
                }
            })
            .buffer_unordered(4)
            .fold(false, |acc, ok| async move { acc || ok })
            .await;
        if any_downloaded {
            let _ = events.send(ClientEvent::ContactsUpdated);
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
                reply_to_message_id: None,
                mentions: Vec::new(),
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
