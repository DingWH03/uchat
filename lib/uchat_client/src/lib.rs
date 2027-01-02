pub mod api;
pub mod avatar;
pub mod event;
pub mod secure_store;
pub mod state;
pub mod storage;
pub mod sync;
pub mod tls;
pub mod ws;

use std::collections::HashMap;
use std::sync::atomic::{AtomicBool, AtomicU64, Ordering};
use std::sync::{Arc, Mutex as StdMutex};
use std::time::{Duration, SystemTime, UNIX_EPOCH};

use tokio::sync::{Mutex, broadcast, watch};
use tokio::task::JoinHandle;

use api::ApiClient;
use event::{ClientEvent, ConnectionState};
use secure_store::SecureSessionStore;
use state::AppState;
pub use storage::Conversation;
use storage::Storage;
use sync::SyncService;
use uchat_model::SessionMessage;
use ws::WsClient;

static CLIENT_ID_COUNTER: AtomicU64 = AtomicU64::new(0);

fn generate_client_id() -> u64 {
    let now = SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .map(|d| d.as_millis() as u64)
        .unwrap_or(0);
    let seq = CLIENT_ID_COUNTER.fetch_add(1, Ordering::Relaxed) & 0x3ff;
    ((now & 0x001f_ffff_ffff) << 10) | seq
}

/// 执行发送队列：文本经 WS 发送等待 ACK；媒体经 REST 上传并在成功后本地入库。
async fn flush_outbox_with(
    api: &ApiClient,
    storage: &Storage,
    ws: Option<&WsClient>,
    events: &broadcast::Sender<ClientEvent>,
) {
    let pending = match storage.list_outbox().await {
        Ok(list) => list,
        Err(e) => {
            log::warn!("list outbox failed: {}", e);
            return;
        }
    };
    for msg in pending {
        if msg.message_type == "media" {
            let Some(payload) = msg.payload.clone() else {
                let _ = storage.remove_outbox(msg.client_id).await;
                continue;
            };
            let file_name = msg
                .file_name
                .clone()
                .unwrap_or_else(|| "attachment.bin".to_string());
            match api
                .send_media(msg.peer_id, msg.is_group, &file_name, payload)
                .await
            {
                Ok(message) => {
                    let _ = storage.remove_outbox(msg.client_id).await;
                    if let Err(e) = storage
                        .upsert_messages(msg.peer_id, msg.is_group, std::slice::from_ref(&message))
                        .await
                    {
                        log::warn!("store sent media message failed: {}", e);
                    }
                    let _ = events.send(ClientEvent::NewMessage {
                        peer_id: msg.peer_id,
                        is_group: msg.is_group,
                        message,
                    });
                }
                Err(e) => {
                    log::warn!("flush media outbox {} failed: {}", msg.client_id, e);
                    let _ = storage.increment_outbox_attempts(msg.client_id).await;
                }
            }
            continue;
        }
        let Some(ws) = ws else {
            continue;
        };
        let result = if msg.is_group {
            ws.send_group_message_with_meta(
                msg.client_id,
                msg.peer_id,
                &msg.content,
                msg.reply_to_message_id,
                &msg.mentions,
            )
            .await
        } else {
            ws.send_private_message_with_reply(
                msg.client_id,
                msg.peer_id,
                &msg.content,
                msg.reply_to_message_id,
            )
            .await
        };
        if let Err(e) = result {
            log::warn!("flush outbox {} failed: {}", msg.client_id, e);
            let _ = storage.increment_outbox_attempts(msg.client_id).await;
            break;
        }
    }
}

struct SupervisorHandle {
    cancel: watch::Sender<bool>,
    task: JoinHandle<()>,
}

pub struct UchatClient {
    pub api: ApiClient,
    ws: Arc<Mutex<Option<Arc<WsClient>>>>,
    supervisor: Arc<Mutex<Option<SupervisorHandle>>>,
    sync_lock: Arc<Mutex<()>>,
    pub state: Arc<Mutex<AppState>>,
    pub storage: Storage,
    secure_store: SecureSessionStore,
    events: broadcast::Sender<ClientEvent>,
    media_cancels: Arc<StdMutex<HashMap<u64, Arc<AtomicBool>>>>,
}

impl UchatClient {
    pub async fn new(server_url: &str, data_dir: &str) -> anyhow::Result<Self> {
        let extra_ca = tls::default_extra_ca_paths(Some(std::path::Path::new(data_dir)));
        let api = ApiClient::new_with_ca(server_url, &extra_ca)?;
        let storage = Storage::new(data_dir)?;
        let state = AppState::from_storage(&storage).await;
        let secure_store = SecureSessionStore::new(storage.data_dir());
        let (events, _) = broadcast::channel(256);
        Ok(Self {
            api,
            ws: Arc::new(Mutex::new(None)),
            supervisor: Arc::new(Mutex::new(None)),
            sync_lock: Arc::new(Mutex::new(())),
            state: Arc::new(Mutex::new(state)),
            storage,
            secure_store,
            events,
            media_cancels: Arc::new(StdMutex::new(HashMap::new())),
        })
    }

    pub fn subscribe_events(&self) -> broadcast::Receiver<ClientEvent> {
        self.events.subscribe()
    }

    /// 使用本地保存的会话尝试自动登录；过期会话会被清理，网络错误则保留会话待重试。
    pub async fn restore_session(&self) -> anyhow::Result<bool> {
        let (saved_user_id, session_id) = if let Some(saved) = self.secure_store.load()? {
            saved
        } else if let Some(legacy) = self.storage.load_saved_session().await? {
            // 兼容旧版本：将 SQLite 明文会话迁移到加密存储后删除旧记录。
            self.secure_store.save(legacy.0, &legacy.1)?;
            self.storage.clear_all_sessions().await?;
            legacy
        } else {
            return Ok(false);
        };
        self.api.set_session_cookie(&session_id)?;
        match self.api.validate_session().await? {
            Some(_) => {
                let user_info = self.api.get_me().await?;
                if user_info.user_id != saved_user_id {
                    self.api.clear_session_cookie();
                    let _ = self.secure_store.clear();
                    self.storage.clear_all_sessions().await?;
                    return Ok(false);
                }
                {
                    let mut state = self.state.lock().await;
                    state.set_logged_in(user_info.user_id, &session_id, user_info);
                }
                self.sync_all().await?;
                self.connect_ws().await?;
                Ok(true)
            }
            None => {
                self.api.clear_session_cookie();
                let _ = self.secure_store.clear();
                self.storage.clear_all_sessions().await?;
                Ok(false)
            }
        }
    }

    /// 检查服务端协议与最低客户端版本；不兼容时返回带升级地址的错误。
    pub async fn check_server_compatibility(&self) -> anyhow::Result<uchat_model::VersionInfo> {
        let info = self.api.get_version_info().await?;
        let upgrade = if info.upgrade_url.trim().is_empty() {
            uchat_model::version::UPGRADE_URL
        } else {
            info.upgrade_url.as_str()
        };
        if let Some(message) = uchat_model::version::compatibility_error(
            uchat_model::version::RELEASE_VERSION,
            uchat_model::frame::VERSION,
            info.protocol_version,
            &info.min_client_version,
        ) {
            anyhow::bail!("{message}（升级地址：{upgrade}）");
        }
        Ok(info)
    }

    pub async fn login(&self, userid: u32, password: &str) -> anyhow::Result<String> {
        let session_id = self.api.login(userid, password).await?;
        let user_info = self.api.get_me().await?;
        if user_info.user_id != userid {
            anyhow::bail!("登录用户与会话用户不一致");
        }
        self.secure_store.save(userid, &session_id)?;
        self.storage.clear_all_sessions().await?;
        {
            let mut state = self.state.lock().await;
            state.set_logged_in(userid, &session_id, user_info);
        }
        self.sync_all().await?;
        Ok(session_id)
    }

    pub async fn logout(&self) -> anyhow::Result<()> {
        let api_result = self.api.logout().await;
        self.stop_ws().await;
        let user_id = {
            let mut state = self.state.lock().await;
            let user_id = state.user_id;
            state.set_logged_out();
            user_id
        };
        if let Some(uid) = user_id {
            self.storage.clear_session(uid).await?;
        }
        self.secure_store.clear()?;
        self.storage.clear_all_sessions().await?;
        self.api.clear_session_cookie();
        api_result
    }

    pub async fn update_profile(&self, username: &str) -> anyhow::Result<()> {
        self.api.update_me(username).await?;
        let info = self.api.get_me().await?;
        {
            let mut state = self.state.lock().await;
            state.user_info = Some(info);
        }
        Ok(())
    }

    pub async fn upload_avatar(&self, file_name: &str, data: Vec<u8>) -> anyhow::Result<String> {
        let url = self.api.upload_avatar(file_name, data.clone()).await?;
        let info = self.api.get_me().await?;
        if let Some((ext, _)) = avatar::detect_image_type(&data)
            && let Err(e) = self.storage.save_avatar(info.user_id, &data, ext).await
        {
            log::warn!("cache uploaded avatar failed: {}", e);
        }
        {
            let mut state = self.state.lock().await;
            state.user_info = Some(info);
        }
        Ok(url)
    }

    /// 媒体消息同样进入本地 outbox：网络/上传失败时保留文件与元数据，重连/重试时补发。
    pub async fn send_media(
        &self,
        peer_id: u32,
        is_group: bool,
        file_name: &str,
        data: Vec<u8>,
    ) -> anyhow::Result<bool> {
        let client_id = generate_client_id();
        let now = chrono::Utc::now().timestamp_millis();
        self.storage
            .enqueue_media_outbox(client_id, peer_id, is_group, file_name, &data, now)
            .await?;
        self.flush_outbox().await?;
        let queued = self
            .storage
            .list_outbox()
            .await?
            .iter()
            .any(|m| m.client_id == client_id);
        Ok(queued)
    }

    /// 带进度与取消的媒体上传：成功返回 Ok(false)；可重试失败会进入 outbox 并返回 Ok(true)。
    /// 显式取消不上传、不进入 outbox，返回错误信息 `upload cancelled`。
    pub async fn send_media_with_progress(
        &self,
        upload_id: u64,
        peer_id: u32,
        is_group: bool,
        file_name: &str,
        data: Vec<u8>,
    ) -> anyhow::Result<bool> {
        const MAX_MEDIA_BYTES: usize = 25 * 1024 * 1024;
        if data.is_empty() || data.len() > MAX_MEDIA_BYTES {
            anyhow::bail!("媒体文件大小超出限制（最大 25 MiB）");
        }
        let cancel = Arc::new(AtomicBool::new(false));
        self.media_cancels
            .lock()
            .unwrap_or_else(|p| p.into_inner())
            .insert(upload_id, cancel.clone());
        let bytes = bytes::Bytes::from(data);
        let events = self.events.clone();
        let result = self
            .api
            .send_media_with_progress(
                peer_id,
                is_group,
                file_name,
                bytes.clone(),
                cancel.clone(),
                move |sent, total| {
                    let _ = events.send(ClientEvent::MediaUploadProgress {
                        upload_id,
                        peer_id,
                        is_group,
                        sent,
                        total,
                    });
                },
            )
            .await;
        self.media_cancels
            .lock()
            .unwrap_or_else(|p| p.into_inner())
            .remove(&upload_id);
        match result {
            Ok(message) => {
                if let Err(e) = self
                    .storage
                    .upsert_messages(peer_id, is_group, std::slice::from_ref(&message))
                    .await
                {
                    log::warn!("store sent media message failed: {}", e);
                }
                let _ = self.events.send(ClientEvent::NewMessage {
                    peer_id,
                    is_group,
                    message,
                });
                Ok(false)
            }
            Err(e) => {
                if cancel.load(Ordering::Relaxed) {
                    anyhow::bail!("upload cancelled");
                }
                log::warn!("direct media upload failed, queue to outbox: {}", e);
                let client_id = generate_client_id();
                let now = chrono::Utc::now().timestamp_millis();
                self.storage
                    .enqueue_media_outbox(
                        client_id,
                        peer_id,
                        is_group,
                        file_name,
                        bytes.as_ref(),
                        now,
                    )
                    .await?;
                Ok(true)
            }
        }
    }

    pub fn cancel_media_upload(&self, upload_id: u64) -> bool {
        if let Some(flag) = self
            .media_cancels
            .lock()
            .unwrap_or_else(|p| p.into_inner())
            .get(&upload_id)
        {
            flag.store(true, Ordering::Relaxed);
            true
        } else {
            false
        }
    }

    pub async fn list_friend_requests(
        &self,
    ) -> anyhow::Result<Vec<uchat_model::FriendRequestInfo>> {
        self.api.list_friend_requests().await
    }

    pub async fn friend_requests_overview(
        &self,
    ) -> anyhow::Result<uchat_model::FriendRequestOverview> {
        self.api.get_friend_requests_overview().await
    }

    pub async fn accept_friend_request(&self, from_user_id: u32) -> anyhow::Result<()> {
        self.api.accept_friend_request(from_user_id).await?;
        self.refresh_contacts().await
    }

    pub async fn reject_friend_request(&self, from_user_id: u32) -> anyhow::Result<()> {
        self.api.reject_friend_request(from_user_id).await
    }

    pub async fn delete_friend(&self, friend_id: u32) -> anyhow::Result<()> {
        self.api.delete_friend(friend_id).await?;
        self.refresh_contacts().await
    }

    pub async fn get_group_members_detail(
        &self,
        group_id: u32,
    ) -> anyhow::Result<Vec<uchat_model::GroupMemberInfo>> {
        self.api.get_group_members_detail(group_id).await
    }

    pub async fn get_group_info(
        &self,
        group_id: u32,
    ) -> anyhow::Result<uchat_model::GroupDetailedInfo> {
        self.api.get_group_info(group_id).await
    }

    pub async fn request_join_group(&self, group_id: u32) -> anyhow::Result<()> {
        self.api.join_group(group_id).await
    }

    pub async fn list_group_join_requests(
        &self,
        group_id: u32,
    ) -> anyhow::Result<Vec<uchat_model::GroupJoinRequestInfo>> {
        self.api.get_group_join_requests(group_id).await
    }

    pub async fn review_group_join_request(
        &self,
        group_id: u32,
        user_id: u32,
        approve: bool,
    ) -> anyhow::Result<()> {
        self.api
            .review_group_join_request(group_id, user_id, approve)
            .await
    }

    pub async fn update_group_announcement(
        &self,
        group_id: u32,
        announcement: &str,
    ) -> anyhow::Result<()> {
        self.api
            .update_group_announcement(group_id, announcement)
            .await
    }

    pub async fn rename_group(&self, group_id: u32, title: &str) -> anyhow::Result<()> {
        self.api.update_group_name(group_id, title).await?;
        self.refresh_contacts().await
    }

    pub async fn remove_group_member(&self, group_id: u32, user_id: u32) -> anyhow::Result<()> {
        self.api.remove_group_member(group_id, user_id).await
    }

    pub async fn set_group_role(
        &self,
        group_id: u32,
        user_id: u32,
        role: &str,
    ) -> anyhow::Result<()> {
        self.api.set_group_role(group_id, user_id, role).await
    }

    /// 停止 WebSocket 监督任务并关闭当前连接（供退出/切换服务器/重置客户端使用）。
    pub async fn shutdown(&self) {
        self.stop_ws().await;
    }

    async fn stop_ws(&self) {
        let handle = self.supervisor.lock().await.take();
        if let Some(handle) = handle {
            let _ = handle.cancel.send(true);
            handle.task.abort();
            let _ = handle.task.await;
        }
        let ws = self.ws.lock().await.take();
        if let Some(ws) = ws {
            ws.close().await;
        }
    }

    pub async fn connect_ws(&self) -> anyhow::Result<()> {
        let (session_id, user_id) = {
            let state = self.state.lock().await;
            let session_id = state
                .session_id
                .clone()
                .ok_or_else(|| anyhow::anyhow!("not logged in"))?;
            (session_id, state.user_id.unwrap_or(0))
        };
        if user_id == 0 {
            anyhow::bail!("not logged in");
        }

        self.stop_ws().await;

        let ws_url = self.api.ws_url();
        let (cancel_tx, cancel_rx) = watch::channel(false);
        let (init_tx, init_rx) = tokio::sync::oneshot::channel();
        let api = self.api.clone();
        let state = self.state.clone();
        let storage = self.storage.clone_handle();
        let events = self.events.clone();
        let ws_slot = self.ws.clone();
        let sync_lock = self.sync_lock.clone();

        let task = tokio::spawn(async move {
            run_ws_supervisor(
                api, ws_url, session_id, state, storage, events, ws_slot, sync_lock, cancel_rx,
                init_tx,
            )
            .await;
        });
        *self.supervisor.lock().await = Some(SupervisorHandle {
            cancel: cancel_tx,
            task,
        });

        match init_rx.await {
            Ok(Ok(())) => {
                self.sync_all().await?;
                self.flush_outbox().await?;
                Ok(())
            }
            Ok(Err(e)) => {
                self.stop_ws().await;
                Err(e)
            }
            Err(_) => {
                self.stop_ws().await;
                anyhow::bail!("websocket supervisor stopped unexpectedly")
            }
        }
    }

    pub async fn sync_all(&self) -> anyhow::Result<()> {
        let _guard = self.sync_lock.lock().await;
        SyncService::sync_all(&self.api, &self.storage, &self.state, &self.events).await
    }

    pub async fn open_conversation(
        &self,
        peer_id: u32,
        is_group: bool,
    ) -> anyhow::Result<Vec<SessionMessage>> {
        SyncService::open_conversation(&self.api, &self.storage, peer_id, is_group, &self.events)
            .await
    }

    pub async fn get_conversations(&self) -> anyhow::Result<Vec<Conversation>> {
        self.storage.load_conversations().await
    }

    pub async fn get_local_avatar_path(&self, user_id: u32) -> anyhow::Result<Option<String>> {
        self.storage.get_avatar_local_path(user_id).await
    }

    /// 消息先写入本地 outbox 再尝试发送：断线/失败时自动排队，重连后补发，收到 ACK 后移除。
    pub async fn send_message(&self, receiver: u32, message: &str) -> anyhow::Result<()> {
        self.send_message_with_reply(receiver, message, None).await
    }

    pub async fn send_message_with_reply(
        &self,
        receiver: u32,
        message: &str,
        reply_to_message_id: Option<u64>,
    ) -> anyhow::Result<()> {
        let client_id = generate_client_id();
        let now = chrono::Utc::now().timestamp_millis();
        self.storage
            .enqueue_message_outbox(
                client_id,
                receiver,
                false,
                message,
                now,
                reply_to_message_id,
                &[],
            )
            .await?;
        self.flush_outbox().await
    }

    pub async fn send_group_message(&self, group_id: u32, message: &str) -> anyhow::Result<()> {
        self.send_group_message_with_meta(group_id, message, None, &[])
            .await
    }

    pub async fn send_group_message_with_meta(
        &self,
        group_id: u32,
        message: &str,
        reply_to_message_id: Option<u64>,
        mentions: &[u32],
    ) -> anyhow::Result<()> {
        let client_id = generate_client_id();
        let now = chrono::Utc::now().timestamp_millis();
        self.storage
            .enqueue_message_outbox(
                client_id,
                group_id,
                true,
                message,
                now,
                reply_to_message_id,
                mentions,
            )
            .await?;
        self.flush_outbox().await
    }

    pub async fn flush_outbox(&self) -> anyhow::Result<()> {
        let ws = self.ws.lock().await.clone();
        flush_outbox_with(&self.api, &self.storage, ws.as_deref(), &self.events).await;
        Ok(())
    }

    pub async fn edit_message(
        &self,
        message_id: u64,
        is_group: bool,
        message: &str,
    ) -> anyhow::Result<()> {
        let ws = self.ws.lock().await.clone();
        let ws = ws.ok_or_else(|| anyhow::anyhow!("websocket not connected"))?;
        ws.send_edit_message(message_id, is_group, message).await
    }

    pub async fn recall_message(&self, message_id: u64, is_group: bool) -> anyhow::Result<()> {
        let ws = self.ws.lock().await.clone();
        let ws = ws.ok_or_else(|| anyhow::anyhow!("websocket not connected"))?;
        ws.send_recall_message(message_id, is_group).await
    }

    pub async fn send_typing(&self, peer_id: u32, is_group: bool) -> anyhow::Result<()> {
        let ws = self.ws.lock().await.clone();
        if let Some(ws) = ws {
            let _ = ws.send_typing(peer_id, is_group).await;
        }
        Ok(())
    }

    pub async fn refresh_contacts(&self) -> anyhow::Result<()> {
        let _guard = self.sync_lock.lock().await;
        if let Some(contacts) =
            SyncService::sync_contacts(&self.api, &self.storage, &self.events).await?
        {
            self.state.lock().await.update_contacts(contacts);
        }
        Ok(())
    }

    pub async fn refresh_friends(&self) -> anyhow::Result<()> {
        let friends = self.api.list_friends().await?;
        let groups = {
            let mut state = self.state.lock().await;
            state.friends = friends.clone();
            state.groups.clone()
        };
        self.storage
            .upsert_contacts(&uchat_model::ContactList { friends, groups })
            .await?;
        Ok(())
    }

    pub async fn refresh_groups(&self) -> anyhow::Result<()> {
        let groups = self.api.list_groups().await?;
        let friends = {
            let mut state = self.state.lock().await;
            state.groups = groups.clone();
            state.friends.clone()
        };
        self.storage
            .upsert_contacts(&uchat_model::ContactList { friends, groups })
            .await?;
        Ok(())
    }

    pub async fn get_state_snapshot(&self) -> state::StateSnapshot {
        let state = self.state.lock().await;
        state.snapshot()
    }

    pub async fn get_contacts_local(&self) -> anyhow::Result<uchat_model::ContactList> {
        self.storage.load_contacts().await
    }

    pub async fn query_local_messages(
        &self,
        peer_id: u32,
        is_group: bool,
        before_ts: Option<i64>,
        before_id: Option<u64>,
        limit: u32,
    ) -> anyhow::Result<Vec<SessionMessage>> {
        self.storage
            .query_messages(peer_id, is_group, before_ts, before_id, limit)
            .await
    }

    pub async fn search_messages(
        &self,
        query: &str,
        peer_id: Option<u32>,
        is_group: Option<bool>,
        before_ts: Option<i64>,
        before_id: Option<u64>,
        limit: u32,
    ) -> anyhow::Result<Vec<storage::MessageSearchHit>> {
        self.storage
            .search_messages(query, peer_id, is_group, before_ts, before_id, limit)
            .await
    }

    pub async fn delete_group_file(&self, group_id: u32, message_id: u64) -> anyhow::Result<()> {
        self.api.delete_group_file(group_id, message_id).await
    }

    pub async fn list_group_files(
        &self,
        group_id: u32,
        before_ts: Option<i64>,
        before_id: Option<u64>,
        limit: u32,
    ) -> anyhow::Result<Vec<uchat_model::GroupFileInfo>> {
        self.api
            .get_group_files(group_id, before_ts, before_id, limit)
            .await
    }

    pub async fn set_group_member_mute(
        &self,
        group_id: u32,
        user_id: u32,
        mute_seconds: Option<u64>,
    ) -> anyhow::Result<()> {
        self.api
            .set_group_member_mute(group_id, user_id, mute_seconds)
            .await
    }

    pub async fn set_group_mute_all(&self, group_id: u32, muted: bool) -> anyhow::Result<()> {
        self.api.set_group_mute_all(group_id, muted).await
    }

    pub async fn list_conversation_reactions(
        &self,
        peer_id: u32,
        is_group: bool,
    ) -> anyhow::Result<Vec<uchat_model::MessageReactionUpdate>> {
        match self
            .api
            .list_conversation_reactions(peer_id, is_group)
            .await
        {
            Ok(list) => {
                if let Err(e) = self.storage.apply_reaction_updates(&list).await {
                    log::warn!("store conversation reactions failed: {}", e);
                }
                Ok(list)
            }
            Err(e) => {
                log::warn!("fetch conversation reactions failed, using local: {}", e);
                self.storage
                    .load_conversation_reactions(peer_id, is_group)
                    .await
            }
        }
    }

    pub async fn set_message_reaction(
        &self,
        message_id: u64,
        is_group: bool,
        emoji: &str,
        enabled: bool,
    ) -> anyhow::Result<Vec<uchat_model::ReactionGroup>> {
        let reactions = self
            .api
            .set_message_reaction(message_id, is_group, emoji, enabled)
            .await?;
        if let Err(e) = self
            .storage
            .replace_message_reactions(message_id, is_group, &reactions)
            .await
        {
            log::warn!("store message reaction failed: {}", e);
        }
        Ok(reactions)
    }

    pub async fn set_message_favorite(
        &self,
        message_id: u64,
        is_group: bool,
        favorite: bool,
    ) -> anyhow::Result<()> {
        self.api
            .set_message_favorite(message_id, is_group, favorite)
            .await
    }

    pub async fn list_message_favorites(
        &self,
        before_ts: Option<i64>,
        before_id: Option<u64>,
        limit: u32,
    ) -> anyhow::Result<Vec<uchat_model::FavoriteMessage>> {
        self.api
            .list_message_favorites(before_ts, before_id, limit)
            .await
    }

    pub async fn set_message_pin(
        &self,
        message_id: u64,
        is_group: bool,
        pinned: bool,
    ) -> anyhow::Result<()> {
        self.api.set_message_pin(message_id, is_group, pinned).await
    }

    pub async fn list_pinned_messages(
        &self,
        peer_id: u32,
        is_group: bool,
    ) -> anyhow::Result<Vec<SessionMessage>> {
        self.api.list_pinned_messages(peer_id, is_group).await
    }

    pub async fn forward_messages(
        &self,
        messages: Vec<(u64, bool)>,
        targets: Vec<(u32, bool)>,
    ) -> anyhow::Result<Vec<SessionMessage>> {
        self.api.forward_messages(messages, targets).await
    }

    pub async fn search_conversation_messages(
        &self,
        peer_id: u32,
        is_group: bool,
        query: &str,
        before_ts: Option<i64>,
        before_id: Option<u64>,
        limit: u32,
    ) -> anyhow::Result<Vec<SessionMessage>> {
        self.api
            .search_conversation_messages(peer_id, is_group, query, before_ts, before_id, limit)
            .await
    }

    pub async fn search_global_messages(
        &self,
        query: &str,
        before_ts: Option<i64>,
        before_id: Option<u64>,
        before_group: Option<bool>,
        limit: u32,
    ) -> anyhow::Result<Vec<uchat_model::GlobalSearchHit>> {
        self.api
            .search_global_messages(query, before_ts, before_id, before_group, limit)
            .await
    }

    pub async fn export_conversation_messages(
        &self,
        peer_id: u32,
        is_group: bool,
        before_ts: Option<i64>,
        before_id: Option<u64>,
        limit: u32,
    ) -> anyhow::Result<Vec<uchat_model::SessionMessage>> {
        self.api
            .export_conversation_messages(peer_id, is_group, before_ts, before_id, limit)
            .await
    }

    pub async fn get_notification_settings(
        &self,
    ) -> anyhow::Result<uchat_model::NotificationSettings> {
        self.api.get_notification_settings().await
    }

    pub async fn update_notification_settings(
        &self,
        push_enabled: bool,
        dnd_until: Option<i64>,
    ) -> anyhow::Result<uchat_model::NotificationSettings> {
        self.api
            .update_notification_settings(push_enabled, dnd_until)
            .await
    }

    #[allow(clippy::too_many_arguments)]
    pub async fn update_notification_settings_full(
        &self,
        push_enabled: bool,
        dnd_until: Option<i64>,
        notify_private: Option<bool>,
        notify_group: Option<bool>,
        quiet_start_minute: Option<u32>,
        quiet_end_minute: Option<u32>,
        timezone_offset_minutes: Option<i32>,
    ) -> anyhow::Result<uchat_model::NotificationSettings> {
        self.api
            .update_notification_settings_full(
                push_enabled,
                dnd_until,
                notify_private,
                notify_group,
                quiet_start_minute,
                quiet_end_minute,
                timezone_offset_minutes,
            )
            .await
    }

    pub async fn get_conversation_mute(
        &self,
        peer_id: u32,
        is_group: bool,
    ) -> anyhow::Result<uchat_model::ConversationMuteInfo> {
        self.api.get_conversation_mute(peer_id, is_group).await
    }

    pub async fn set_conversation_mute(
        &self,
        peer_id: u32,
        is_group: bool,
        muted: bool,
        muted_until: Option<i64>,
    ) -> anyhow::Result<uchat_model::ConversationMuteInfo> {
        self.api
            .set_conversation_mute(peer_id, is_group, muted, muted_until)
            .await
    }

    pub async fn list_sessions(&self) -> anyhow::Result<Vec<uchat_model::UserSessionInfo>> {
        self.api.list_sessions().await
    }

    pub async fn revoke_session(&self, session_key: &str) -> anyhow::Result<()> {
        self.api.revoke_session(session_key).await
    }
}

async fn wait_cancel(rx: &mut watch::Receiver<bool>) {
    if *rx.borrow() {
        return;
    }
    let _ = rx.wait_for(|v| *v).await;
}

fn emit_state(events: &broadcast::Sender<ClientEvent>, state: ConnectionState) {
    let _ = events.send(ClientEvent::ConnectionStateChanged { state });
}

/// 指数退避（0..5 对应约 0.75s~30s），加入时间戳抖动避免多客户端同时重连。
fn backoff_delay(attempt: u32) -> Duration {
    let exp = attempt.min(5);
    let base_ms = (1000u64 << exp).min(30_000);
    let seed = SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .map(|d| d.subsec_nanos() as u64)
        .unwrap_or(0);
    let jitter_span = base_ms / 4 + 1;
    let jitter = seed % jitter_span;
    Duration::from_millis(base_ms.saturating_sub(base_ms / 4) + jitter)
}

#[allow(clippy::too_many_arguments)]
async fn run_ws_supervisor(
    api: ApiClient,
    ws_url: String,
    session_id: String,
    state: Arc<Mutex<AppState>>,
    storage: Storage,
    events: broadcast::Sender<ClientEvent>,
    ws_slot: Arc<Mutex<Option<Arc<WsClient>>>>,
    sync_lock: Arc<Mutex<()>>,
    mut cancel_rx: watch::Receiver<bool>,
    init_tx: tokio::sync::oneshot::Sender<anyhow::Result<()>>,
) {
    let mut initial = Some(init_tx);
    let mut attempt = 0u32;

    loop {
        if *cancel_rx.borrow() {
            break;
        }
        emit_state(
            &events,
            if initial.is_some() {
                ConnectionState::Connecting
            } else {
                ConnectionState::Reconnecting
            },
        );

        match WsClient::connect(
            &ws_url,
            &session_id,
            state.clone(),
            storage.clone_handle(),
            events.clone(),
        )
        .await
        {
            Ok(client) => {
                let client = Arc::new(client);
                *ws_slot.lock().await = Some(client.clone());
                emit_state(&events, ConnectionState::Online);
                attempt = 0;
                if let Some(tx) = initial.take() {
                    let _ = tx.send(Ok(()));
                } else {
                    // 断线重连成功后按游标补偿同步并补发离线队列。
                    let _guard = sync_lock.lock().await;
                    if let Err(e) = SyncService::sync_all(&api, &storage, &state, &events).await {
                        log::warn!("ws reconnect sync failed: {}", e);
                    }
                    flush_outbox_with(&api, &storage, Some(&client), &events).await;
                }

                tokio::select! {
                    _ = client.wait_closed() => {}
                    _ = wait_cancel(&mut cancel_rx) => {
                        client.close().await;
                    }
                }

                {
                    let mut slot = ws_slot.lock().await;
                    if slot
                        .as_ref()
                        .is_some_and(|current| Arc::ptr_eq(current, &client))
                    {
                        *slot = None;
                    }
                }
                if *cancel_rx.borrow() {
                    break;
                }

                emit_state(&events, ConnectionState::Reconnecting);
                let delay = backoff_delay(attempt);
                attempt = attempt.saturating_add(1);
                tokio::select! {
                    _ = wait_cancel(&mut cancel_rx) => break,
                    _ = tokio::time::sleep(delay) => {}
                }
            }
            Err(e) => {
                if WsClient::is_auth_failure(&e) {
                    if let Some(tx) = initial.take() {
                        let _ = tx.send(Err(e));
                    } else {
                        log::warn!("ws reconnect auth failed");
                        emit_state(&events, ConnectionState::AuthFailed);
                    }
                    break;
                }
                if let Some(tx) = initial.take() {
                    let _ = tx.send(Err(e));
                    break;
                }
                log::warn!("ws reconnect failed: {}", e);
                emit_state(&events, ConnectionState::Reconnecting);
                let delay = backoff_delay(attempt);
                attempt = attempt.saturating_add(1);
                tokio::select! {
                    _ = wait_cancel(&mut cancel_rx) => break,
                    _ = tokio::time::sleep(delay) => {}
                }
            }
        }
    }

    *ws_slot.lock().await = None;
    emit_state(&events, ConnectionState::Disconnected);
}

#[cfg(test)]
mod tests {
    use super::backoff_delay;
    use std::sync::Arc;
    use std::sync::atomic::{AtomicBool, Ordering};

    #[test]
    fn reconnect_backoff_is_bounded_and_grows() {
        for attempt in 0..10 {
            let d = backoff_delay(attempt).as_millis();
            assert!(d >= 750, "attempt {attempt}: {d}");
            assert!(d <= 30_000, "attempt {attempt}: {d}");
        }
        let min_late = backoff_delay(5).as_millis();
        assert!(min_late >= 22_500);
    }

    #[tokio::test]
    async fn cancel_media_upload_marks_flag() {
        let dir = std::env::temp_dir().join(format!(
            "uchat-cancel-test-{}-{}",
            std::process::id(),
            std::time::SystemTime::now()
                .duration_since(std::time::UNIX_EPOCH)
                .unwrap()
                .as_nanos()
        ));
        let client = crate::UchatClient::new("http://127.0.0.1:1", &dir.to_string_lossy())
            .await
            .unwrap();
        let flag = Arc::new(AtomicBool::new(false));
        client
            .media_cancels
            .lock()
            .unwrap()
            .insert(42, flag.clone());
        assert!(client.cancel_media_upload(42));
        assert!(flag.load(Ordering::Relaxed));
        assert!(!client.cancel_media_upload(43));
        let _ = std::fs::remove_dir_all(dir);
    }
}
