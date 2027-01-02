use std::path::PathBuf;
use std::sync::{Arc, OnceLock};

use once_cell::sync::Lazy;
use tokio::sync::Mutex;
use uchat_client::UchatClient;
use uchat_client::event::{ClientEvent, ConnectionState};
use uchat_model::{ContactList, SessionMessage, UserDetailedInfo};

static CLIENT: Lazy<Mutex<Option<Arc<UchatClient>>>> = Lazy::new(|| Mutex::new(None));
static LOG_BASE_DIR: OnceLock<PathBuf> = OnceLock::new();

fn init_logging(data_dir: &str) {
    let base = PathBuf::from(data_dir);
    let _ = LOG_BASE_DIR.set(base.clone());
    let level = if cfg!(debug_assertions) {
        uchat_logging::LogLevel::Debug
    } else {
        uchat_logging::LogLevel::Info
    };
    if let Err(e) = uchat_logging::init_from_env(
        "uchat",
        Some(base.join("logs")),
        level,
        cfg!(debug_assertions),
    ) {
        eprintln!("[log] 初始化失败: {e}");
    }
    log::info!(target: "uchat::client", "客户端日志初始化完成");
}

async fn get_client() -> anyhow::Result<Arc<UchatClient>> {
    let guard = CLIENT.lock().await;
    guard
        .as_ref()
        .ok_or_else(|| anyhow::anyhow!("client not initialized"))
        .cloned()
}

#[flutter_rust_bridge::frb(init)]
pub fn init_app() {
    flutter_rust_bridge::setup_default_user_utils();
}

/// 将 Flutter UI 日志转发到前后端共享的持久化日志。
#[flutter_rust_bridge::frb(sync)]
pub fn log_message(level: String, target: String, message: String) {
    let level = uchat_logging::LogLevel::parse(&level).unwrap_or(uchat_logging::LogLevel::Info);
    uchat_logging::log_with_level(level, &target, &message);
}

/// 返回当前客户端持久化日志文件路径（受 UCHAT_LOG_DIR 覆盖）。
#[flutter_rust_bridge::frb(sync)]
pub fn diagnostics_log_path() -> Option<String> {
    uchat_logging::active_log_path("uchat", LOG_BASE_DIR.get().map(PathBuf::as_path))
        .map(|path| path.display().to_string())
}

/// 读取并脱敏有界日志尾部，用于 Flutter 诊断页面展示。
#[flutter_rust_bridge::frb(sync)]
pub fn diagnostics_log_tail(max_lines: u32, max_bytes: u32) -> Option<String> {
    uchat_logging::flush();
    uchat_logging::read_redacted_log_tail(
        "uchat",
        LOG_BASE_DIR.get().map(PathBuf::as_path),
        max_lines as usize,
        max_bytes as usize,
    )
}

async fn replace_client(server_url: String, data_dir: String) -> anyhow::Result<()> {
    init_logging(&data_dir);
    log::info!(target: "uchat::client", "初始化客户端连接");
    let client = Arc::new(UchatClient::new(&server_url, &data_dir).await?);
    match client.check_server_compatibility().await {
        Ok(info) => {
            log::info!(
                target: "uchat::client",
                "服务器版本 {} 协议 v{}，最低客户端版本 {}",
                info.server_version,
                info.protocol_version,
                info.min_client_version
            );
        }
        Err(e) => {
            let msg = e.to_string();
            if msg.contains("不兼容") || msg.contains("最低支持版本") {
                return Err(anyhow::anyhow!(msg));
            }
            log::warn!("获取服务器版本信息失败，跳过兼容性预检: {}", e);
        }
    }
    let old = {
        let mut guard = CLIENT.lock().await;
        guard.replace(client.clone())
    };
    if let Some(old) = old {
        old.shutdown().await;
    }
    match client.restore_session().await {
        Ok(restored) => log::debug!("auto login restored={restored}"),
        Err(e) => log::warn!("auto login skipped: {}", e),
    }
    Ok(())
}

pub async fn init_client(server_url: String, data_dir: String) -> anyhow::Result<()> {
    replace_client(server_url, data_dir).await
}

pub async fn reset_client(server_url: String, data_dir: String) -> anyhow::Result<()> {
    replace_client(server_url, data_dir).await
}

pub async fn login(userid: u32, password: String) -> anyhow::Result<String> {
    let client = get_client().await?;
    client.login(userid, &password).await
}

pub async fn register(username: String, password: String) -> anyhow::Result<u32> {
    let client = get_client().await?;
    client.api.register(&username, &password).await
}

pub async fn logout() -> anyhow::Result<()> {
    let client = get_client().await?;
    client.logout().await
}

pub async fn register_push_token(
    token: String,
    platform: String,
    provider: String,
) -> anyhow::Result<()> {
    let client = get_client().await?;
    client
        .api
        .register_push_token(&token, Some(&platform), Some(&provider))
        .await
}

pub async fn unregister_push_token(token: String) -> anyhow::Result<()> {
    let client = get_client().await?;
    client.api.unregister_push_token(&token).await
}

pub async fn connect_ws() -> anyhow::Result<()> {
    let client = get_client().await?;
    client.connect_ws().await
}

pub async fn sync_all() -> anyhow::Result<()> {
    let client = get_client().await?;
    client.sync_all().await
}

pub async fn send_message(receiver: u32, message: String) -> anyhow::Result<()> {
    let client = get_client().await?;
    client.send_message(receiver, &message).await
}

pub async fn send_message_with_reply(
    receiver: u32,
    message: String,
    reply_to_message_id: Option<u64>,
) -> anyhow::Result<()> {
    let client = get_client().await?;
    client
        .send_message_with_reply(receiver, &message, reply_to_message_id)
        .await
}

pub async fn send_group_message(group_id: u32, message: String) -> anyhow::Result<()> {
    let client = get_client().await?;
    client.send_group_message(group_id, &message).await
}

pub async fn send_group_message_with_meta(
    group_id: u32,
    message: String,
    reply_to_message_id: Option<u64>,
    mentions: Vec<u32>,
) -> anyhow::Result<()> {
    let client = get_client().await?;
    client
        .send_group_message_with_meta(group_id, &message, reply_to_message_id, &mentions)
        .await
}

pub async fn search_messages(
    query: String,
    peer_id: Option<u32>,
    is_group: Option<bool>,
    before_ts: Option<i64>,
    before_id: Option<u64>,
    limit: u32,
) -> anyhow::Result<Vec<SearchMessageDto>> {
    let client = get_client().await?;
    let hits = client
        .search_messages(&query, peer_id, is_group, before_ts, before_id, limit)
        .await?;
    Ok(hits.into_iter().map(SearchMessageDto::from).collect())
}

pub async fn get_contacts_local() -> anyhow::Result<ContactListDto> {
    let client = get_client().await?;
    let contacts = client.get_contacts_local().await?;
    Ok(ContactListDto::from(contacts))
}

pub async fn refresh_contacts() -> anyhow::Result<()> {
    let client = get_client().await?;
    client.refresh_contacts().await
}

pub async fn add_friend(user_id: u32) -> anyhow::Result<()> {
    let client = get_client().await?;
    client.api.add_friend(user_id).await?;
    client.refresh_contacts().await
}

pub async fn create_group(name: String, members: Vec<u32>) -> anyhow::Result<u32> {
    let client = get_client().await?;
    let group_id = client.api.create_group(&name, members).await?;
    client.refresh_contacts().await?;
    Ok(group_id)
}

pub async fn get_group_info_json(group_id: u32) -> anyhow::Result<String> {
    let client = get_client().await?;
    let info = client.get_group_info(group_id).await?;
    Ok(serde_json::to_string(&info)?)
}

pub async fn join_group(group_id: u32) -> anyhow::Result<()> {
    let client = get_client().await?;
    client.request_join_group(group_id).await
}

pub async fn get_group_join_requests_json(group_id: u32) -> anyhow::Result<String> {
    let client = get_client().await?;
    let list = client.list_group_join_requests(group_id).await?;
    Ok(serde_json::to_string(&list)?)
}

pub async fn review_group_join_request(
    group_id: u32,
    user_id: u32,
    approve: bool,
) -> anyhow::Result<()> {
    let client = get_client().await?;
    client
        .review_group_join_request(group_id, user_id, approve)
        .await
}

pub async fn update_group_announcement(group_id: u32, announcement: String) -> anyhow::Result<()> {
    let client = get_client().await?;
    client
        .update_group_announcement(group_id, &announcement)
        .await
}

pub async fn get_group_files_json(
    group_id: u32,
    before_ts: Option<i64>,
    before_id: Option<u64>,
    limit: u32,
) -> anyhow::Result<String> {
    let client = get_client().await?;
    let list = client
        .list_group_files(group_id, before_ts, before_id, limit)
        .await?;
    Ok(serde_json::to_string(&list)?)
}

pub async fn set_group_member_mute(
    group_id: u32,
    user_id: u32,
    mute_seconds: Option<u64>,
) -> anyhow::Result<()> {
    let client = get_client().await?;
    client
        .set_group_member_mute(group_id, user_id, mute_seconds)
        .await
}

pub async fn set_group_mute_all(group_id: u32, muted: bool) -> anyhow::Result<()> {
    let client = get_client().await?;
    client.set_group_mute_all(group_id, muted).await
}

pub async fn list_conversation_reactions_json(
    peer_id: u32,
    is_group: bool,
) -> anyhow::Result<String> {
    let client = get_client().await?;
    let list = client
        .list_conversation_reactions(peer_id, is_group)
        .await?;
    Ok(serde_json::to_string(&list)?)
}

pub async fn set_message_reaction_json(
    message_id: u64,
    is_group: bool,
    emoji: String,
    enabled: bool,
) -> anyhow::Result<String> {
    let client = get_client().await?;
    let reactions = client
        .set_message_reaction(message_id, is_group, &emoji, enabled)
        .await?;
    Ok(serde_json::to_string(&reactions)?)
}

pub async fn set_message_favorite(
    message_id: u64,
    is_group: bool,
    favorite: bool,
) -> anyhow::Result<()> {
    let client = get_client().await?;
    client
        .set_message_favorite(message_id, is_group, favorite)
        .await
}

pub async fn list_favorites_json(
    before_ts: Option<i64>,
    before_id: Option<u64>,
    limit: u32,
) -> anyhow::Result<String> {
    let client = get_client().await?;
    let list = client
        .list_message_favorites(before_ts, before_id, limit)
        .await?;
    Ok(serde_json::to_string(&list)?)
}

pub async fn set_message_pin(message_id: u64, is_group: bool, pinned: bool) -> anyhow::Result<()> {
    let client = get_client().await?;
    client.set_message_pin(message_id, is_group, pinned).await
}

pub async fn list_pinned_messages_json(peer_id: u32, is_group: bool) -> anyhow::Result<String> {
    let client = get_client().await?;
    let list = client.list_pinned_messages(peer_id, is_group).await?;
    Ok(serde_json::to_string(&list)?)
}

pub async fn forward_messages_json(
    messages_json: String,
    targets_json: String,
) -> anyhow::Result<String> {
    let client = get_client().await?;
    let messages: Vec<uchat_model::request::ForwardMessageItem> =
        serde_json::from_str(&messages_json)?;
    let targets: Vec<uchat_model::request::ForwardTarget> = serde_json::from_str(&targets_json)?;
    let list = client
        .forward_messages(
            messages
                .into_iter()
                .map(|m| (m.message_id, m.is_group))
                .collect(),
            targets
                .into_iter()
                .map(|t| (t.peer_id, t.is_group))
                .collect(),
        )
        .await?;
    Ok(serde_json::to_string(&list)?)
}

pub async fn search_server_messages(
    peer_id: u32,
    is_group: bool,
    query: String,
    before_ts: Option<i64>,
    before_id: Option<u64>,
    limit: u32,
) -> anyhow::Result<Vec<ChatMessageDto>> {
    let client = get_client().await?;
    let list = client
        .search_conversation_messages(peer_id, is_group, &query, before_ts, before_id, limit)
        .await?;
    Ok(list.into_iter().map(ChatMessageDto::from).collect())
}

pub async fn search_global_messages_json(query: String, limit: u32) -> anyhow::Result<String> {
    let client = get_client().await?;
    let list = client
        .search_global_messages(&query, None, None, None, limit)
        .await?;
    Ok(serde_json::to_string(&list)?)
}

pub async fn export_conversation_messages(
    peer_id: u32,
    is_group: bool,
    limit: u32,
) -> anyhow::Result<Vec<ChatMessageDto>> {
    let client = get_client().await?;
    let list = client
        .export_conversation_messages(peer_id, is_group, None, None, limit)
        .await?;
    Ok(list.into_iter().map(ChatMessageDto::from).collect())
}

pub async fn get_notification_settings_json() -> anyhow::Result<String> {
    let client = get_client().await?;
    let settings = client.get_notification_settings().await?;
    Ok(serde_json::to_string(&settings)?)
}

pub async fn update_notification_settings_json(
    push_enabled: bool,
    dnd_until: Option<i64>,
    notify_private: Option<bool>,
    notify_group: Option<bool>,
    quiet_start_minute: Option<u32>,
    quiet_end_minute: Option<u32>,
    timezone_offset_minutes: Option<i32>,
) -> anyhow::Result<String> {
    let client = get_client().await?;
    let settings = client
        .update_notification_settings_full(
            push_enabled,
            dnd_until,
            notify_private,
            notify_group,
            quiet_start_minute,
            quiet_end_minute,
            timezone_offset_minutes,
        )
        .await?;
    Ok(serde_json::to_string(&settings)?)
}

pub async fn delete_group_file_json(group_id: u32, message_id: u64) -> anyhow::Result<()> {
    let client = get_client().await?;
    client.api.delete_group_file(group_id, message_id).await
}

pub async fn get_conversation_mute_json(peer_id: u32, is_group: bool) -> anyhow::Result<String> {
    let client = get_client().await?;
    let info = client.get_conversation_mute(peer_id, is_group).await?;
    Ok(serde_json::to_string(&info)?)
}

pub async fn set_conversation_mute_json(
    peer_id: u32,
    is_group: bool,
    muted: bool,
    muted_until: Option<i64>,
) -> anyhow::Result<String> {
    let client = get_client().await?;
    let info = client
        .set_conversation_mute(peer_id, is_group, muted, muted_until)
        .await?;
    Ok(serde_json::to_string(&info)?)
}

pub async fn list_sessions_json() -> anyhow::Result<String> {
    let client = get_client().await?;
    let list = client.list_sessions().await?;
    Ok(serde_json::to_string(&list)?)
}

pub async fn revoke_session(session_key: String) -> anyhow::Result<()> {
    let client = get_client().await?;
    client.revoke_session(&session_key).await
}

pub async fn get_conversations() -> anyhow::Result<Vec<ConversationDto>> {
    let client = get_client().await?;
    let convs = client.get_conversations().await?;
    Ok(convs.into_iter().map(ConversationDto::from).collect())
}

pub async fn open_conversation(
    peer_id: u32,
    is_group: bool,
) -> anyhow::Result<Vec<ChatMessageDto>> {
    let client = get_client().await?;
    let messages = client.open_conversation(peer_id, is_group).await?;
    Ok(messages.into_iter().map(ChatMessageDto::from).collect())
}

pub async fn query_local_messages(
    peer_id: u32,
    is_group: bool,
    before_ts: Option<i64>,
    before_id: Option<u64>,
    limit: u32,
) -> anyhow::Result<Vec<ChatMessageDto>> {
    let client = get_client().await?;
    let messages = client
        .query_local_messages(peer_id, is_group, before_ts, before_id, limit)
        .await?;
    Ok(messages.into_iter().map(ChatMessageDto::from).collect())
}

pub async fn get_state_snapshot() -> anyhow::Result<ClientStateDto> {
    let client = get_client().await?;
    let snapshot = client.get_state_snapshot().await;
    Ok(ClientStateDto {
        logged_in: snapshot.logged_in,
        user_id: snapshot.user_id,
        username: snapshot.user_info.as_ref().map(|u| u.username.clone()),
        avatar_url: snapshot
            .user_info
            .as_ref()
            .and_then(|u| u.avatar_url.clone()),
    })
}

pub async fn get_me() -> anyhow::Result<UserInfoDto> {
    let client = get_client().await?;
    let info = client.api.get_me().await?;
    Ok(UserInfoDto::from(info))
}

pub async fn update_profile(username: String) -> anyhow::Result<()> {
    let client = get_client().await?;
    client.update_profile(&username).await
}

pub async fn upload_avatar(file_name: String, data: Vec<u8>) -> anyhow::Result<String> {
    let client = get_client().await?;
    client.upload_avatar(&file_name, data).await
}

pub async fn send_media_message(
    peer_id: u32,
    is_group: bool,
    file_name: String,
    data: Vec<u8>,
) -> anyhow::Result<String> {
    let client = get_client().await?;
    let queued = client
        .send_media(peer_id, is_group, &file_name, data)
        .await?;
    Ok(serde_json::json!({ "queued": queued }).to_string())
}

pub async fn send_media_message_with_progress(
    upload_id: u64,
    peer_id: u32,
    is_group: bool,
    file_name: String,
    data: Vec<u8>,
) -> anyhow::Result<bool> {
    let client = get_client().await?;
    client
        .send_media_with_progress(upload_id, peer_id, is_group, &file_name, data)
        .await
}

pub fn cancel_media_upload(upload_id: u64) -> anyhow::Result<bool> {
    let client = CLIENT
        .try_lock()
        .map_err(|_| anyhow::anyhow!("client busy"))?
        .as_ref()
        .ok_or_else(|| anyhow::anyhow!("client not initialized"))?
        .clone();
    Ok(client.cancel_media_upload(upload_id))
}

pub async fn get_friend_requests_json() -> anyhow::Result<String> {
    let client = get_client().await?;
    match client.friend_requests_overview().await {
        Ok(overview) => Ok(serde_json::to_string(&overview)?),
        Err(err) => {
            log::warn!("好友申请概览接口不可用，回退旧接口: {}", err);
            let list = client.list_friend_requests().await?;
            let incoming = list
                .into_iter()
                .map(|r| uchat_model::FriendRequestRecord {
                    user_id: r.from_user_id,
                    username: r.username,
                    avatar_url: r.avatar_url,
                    direction: "incoming".to_string(),
                    status: "pending".to_string(),
                    created_at: 0,
                    handled_at: None,
                })
                .collect();
            let overview = uchat_model::FriendRequestOverview {
                incoming,
                outgoing: Vec::new(),
                history: Vec::new(),
            };
            Ok(serde_json::to_string(&overview)?)
        }
    }
}

pub async fn accept_friend_request(from_user_id: u32) -> anyhow::Result<()> {
    let client = get_client().await?;
    client.accept_friend_request(from_user_id).await
}

pub async fn reject_friend_request(from_user_id: u32) -> anyhow::Result<()> {
    let client = get_client().await?;
    client.reject_friend_request(from_user_id).await
}

pub async fn remove_friend(friend_id: u32) -> anyhow::Result<()> {
    let client = get_client().await?;
    client.delete_friend(friend_id).await
}

pub async fn get_friend_info_json(user_id: u32) -> anyhow::Result<String> {
    let client = get_client().await?;
    let info = client.api.get_friend_info(user_id).await?;
    Ok(serde_json::to_string(&info)?)
}

pub async fn get_group_members_detail_json(group_id: u32) -> anyhow::Result<String> {
    let client = get_client().await?;
    let list = client.get_group_members_detail(group_id).await?;
    Ok(serde_json::to_string(&list)?)
}

pub async fn rename_group(group_id: u32, title: String) -> anyhow::Result<()> {
    let client = get_client().await?;
    client.rename_group(group_id, &title).await
}

pub async fn remove_group_member(group_id: u32, user_id: u32) -> anyhow::Result<()> {
    let client = get_client().await?;
    client.remove_group_member(group_id, user_id).await
}

pub async fn set_group_role(group_id: u32, user_id: u32, role: String) -> anyhow::Result<()> {
    let client = get_client().await?;
    client.set_group_role(group_id, user_id, &role).await
}

pub async fn change_password(
    user_id: u32,
    old_password: String,
    new_password: String,
) -> anyhow::Result<()> {
    let client = get_client().await?;
    client
        .api
        .change_password(user_id, &old_password, &new_password)
        .await
}

pub async fn get_local_avatar_path(user_id: u32) -> anyhow::Result<Option<String>> {
    let client = get_client().await?;
    client.get_local_avatar_path(user_id).await
}

pub async fn send_typing(peer_id: u32, is_group: bool) -> anyhow::Result<()> {
    let client = get_client().await?;
    client.send_typing(peer_id, is_group).await
}

pub async fn edit_message(message_id: u64, is_group: bool, message: String) -> anyhow::Result<()> {
    let client = get_client().await?;
    client.edit_message(message_id, is_group, &message).await
}

pub async fn recall_message(message_id: u64, is_group: bool) -> anyhow::Result<()> {
    let client = get_client().await?;
    client.recall_message(message_id, is_group).await
}

#[derive(Clone, Debug)]
pub struct ClientStateDto {
    pub logged_in: bool,
    pub user_id: Option<u32>,
    pub username: Option<String>,
    pub avatar_url: Option<String>,
}

#[derive(Clone, Debug)]
pub struct UserInfoDto {
    pub user_id: u32,
    pub username: String,
    pub avatar_url: Option<String>,
}

#[derive(Clone, Debug)]
pub struct FriendDto {
    pub user_id: u32,
    pub username: String,
    pub avatar_url: String,
}

#[derive(Clone, Debug)]
pub struct GroupDto {
    pub group_id: u32,
    pub title: String,
}

#[derive(Clone, Debug)]
pub struct ContactListDto {
    pub friends: Vec<FriendDto>,
    pub groups: Vec<GroupDto>,
}

#[derive(Clone, Debug)]
pub struct ConversationDto {
    pub peer_id: u32,
    pub is_group: bool,
    pub title: String,
    pub last_message: String,
    pub last_ts: i64,
    pub unread_count: u32,
    pub avatar_path: Option<String>,
}

#[derive(Clone, Debug)]
pub struct ChatMessageDto {
    pub message_id: u64,
    pub sender_id: u32,
    pub message: String,
    pub timestamp: i64,
    pub message_type: String,
    pub reply_to_message_id: Option<u64>,
    pub mentions: Vec<u32>,
}

#[derive(Clone, Debug)]
pub struct SearchMessageDto {
    pub peer_id: u32,
    pub is_group: bool,
    pub message_id: u64,
    pub sender_id: u32,
    pub message: String,
    pub timestamp: i64,
    pub message_type: String,
    pub reply_to_message_id: Option<u64>,
    pub mentions: Vec<u32>,
}

#[derive(Clone, Debug)]
pub struct ClientEventDto {
    pub kind: String,
    pub peer_id: Option<u32>,
    pub is_group: Option<bool>,
    pub message_json: Option<String>,
}

pub async fn register_event_listener(
    sink: crate::frb_generated::StreamSink<ClientEventDto>,
) -> anyhow::Result<()> {
    let client = get_client().await?;
    let rx = client.subscribe_events();

    tokio::spawn(async move {
        let mut rx = rx;
        loop {
            match rx.recv().await {
                Ok(event) => {
                    let dto = event_to_dto(event);
                    if sink.add(dto).is_err() {
                        break;
                    }
                }
                Err(tokio::sync::broadcast::error::RecvError::Lagged(skipped)) => {
                    log::warn!("event stream lagged {}, triggering resync", skipped);
                    if let Err(e) = client.sync_all().await {
                        log::warn!("resync after lag failed: {}", e);
                    }
                }
                Err(_) => break,
            }
        }
    });

    Ok(())
}

impl From<ContactList> for ContactListDto {
    fn from(value: ContactList) -> Self {
        Self {
            friends: value
                .friends
                .into_iter()
                .map(|f| FriendDto {
                    user_id: f.user_id,
                    username: f.username,
                    avatar_url: f.avatar_url,
                })
                .collect(),
            groups: value
                .groups
                .into_iter()
                .map(|g| GroupDto {
                    group_id: g.group_id,
                    title: g.title,
                })
                .collect(),
        }
    }
}

impl From<uchat_client::Conversation> for ConversationDto {
    fn from(value: uchat_client::Conversation) -> Self {
        Self {
            peer_id: value.peer_id,
            is_group: value.is_group,
            title: value.title,
            last_message: value.last_message,
            last_ts: value.last_ts,
            unread_count: value.unread_count,
            avatar_path: value.avatar_path,
        }
    }
}

impl From<SessionMessage> for ChatMessageDto {
    fn from(value: SessionMessage) -> Self {
        Self {
            message_id: value.message_id,
            sender_id: value.sender_id,
            message: value.message,
            timestamp: value.timestamp,
            message_type: value.message_type.to_string(),
            reply_to_message_id: value.reply_to_message_id,
            mentions: value.mentions,
        }
    }
}

impl From<uchat_client::storage::MessageSearchHit> for SearchMessageDto {
    fn from(value: uchat_client::storage::MessageSearchHit) -> Self {
        Self {
            peer_id: value.peer_id,
            is_group: value.is_group,
            message_id: value.message.message_id,
            sender_id: value.message.sender_id,
            message: value.message.message,
            timestamp: value.message.timestamp,
            message_type: value.message.message_type.to_string(),
            reply_to_message_id: value.message.reply_to_message_id,
            mentions: value.message.mentions,
        }
    }
}

impl From<UserDetailedInfo> for UserInfoDto {
    fn from(value: UserDetailedInfo) -> Self {
        Self {
            user_id: value.user_id,
            username: value.username,
            avatar_url: value.avatar_url,
        }
    }
}

fn connection_state_name(state: ConnectionState) -> &'static str {
    match state {
        ConnectionState::Connecting => "connecting",
        ConnectionState::Online => "online",
        ConnectionState::Reconnecting => "reconnecting",
        ConnectionState::AuthFailed => "auth_failed",
        ConnectionState::Disconnected => "disconnected",
    }
}

fn event_to_dto(event: ClientEvent) -> ClientEventDto {
    match event {
        ClientEvent::NewMessage {
            peer_id,
            is_group,
            message,
        } => ClientEventDto {
            kind: "new_message".to_string(),
            peer_id: Some(peer_id),
            is_group: Some(is_group),
            message_json: serde_json::to_string(&message).ok(),
        },
        ClientEvent::ContactsUpdated => ClientEventDto {
            kind: "contacts_updated".to_string(),
            peer_id: None,
            is_group: None,
            message_json: None,
        },
        ClientEvent::OnlineStatusChanged { user_id, online } => ClientEventDto {
            kind: if online {
                "online".to_string()
            } else {
                "offline".to_string()
            },
            peer_id: Some(user_id),
            is_group: Some(false),
            message_json: None,
        },
        ClientEvent::ConnectionStateChanged { state } => ClientEventDto {
            kind: "connection_state".to_string(),
            peer_id: None,
            is_group: None,
            message_json: Some(connection_state_name(state).to_string()),
        },
        ClientEvent::SyncCompleted => ClientEventDto {
            kind: "sync_completed".to_string(),
            peer_id: None,
            is_group: None,
            message_json: None,
        },
        ClientEvent::ConversationRead { peer_id, is_group } => ClientEventDto {
            kind: "conversation_read".to_string(),
            peer_id: Some(peer_id),
            is_group: Some(is_group),
            message_json: None,
        },
        ClientEvent::MessageAck {
            client_id,
            message_id,
            timestamp,
            peer_id,
            is_group,
        } => ClientEventDto {
            kind: "message_ack".to_string(),
            peer_id: Some(peer_id),
            is_group: Some(is_group),
            message_json: Some(
                serde_json::json!({
                    "client_id": client_id,
                    "message_id": message_id,
                    "timestamp": timestamp,
                })
                .to_string(),
            ),
        },
        ClientEvent::MessageFailed { client_id, error } => ClientEventDto {
            kind: "message_failed".to_string(),
            peer_id: None,
            is_group: None,
            message_json: Some(format!("{}|{}", client_id, error)),
        },
        ClientEvent::MessageUpdated {
            peer_id,
            is_group,
            message,
        } => ClientEventDto {
            kind: "message_updated".to_string(),
            peer_id: Some(peer_id),
            is_group: Some(is_group),
            message_json: serde_json::to_string(&message).ok(),
        },
        ClientEvent::Typing {
            peer_id,
            is_group,
            user_id,
        } => ClientEventDto {
            kind: "typing".to_string(),
            peer_id: Some(peer_id),
            is_group: Some(is_group),
            message_json: Some(serde_json::json!({ "user_id": user_id }).to_string()),
        },
        ClientEvent::MessageReactionsUpdated {
            message_id,
            is_group,
            reactions,
        } => ClientEventDto {
            kind: "message_reactions_updated".to_string(),
            peer_id: None,
            is_group: Some(is_group),
            message_json: Some(
                serde_json::json!({
                    "message_id": message_id,
                    "is_group": is_group,
                    "reactions": reactions,
                })
                .to_string(),
            ),
        },
        ClientEvent::MediaUploadProgress {
            upload_id,
            peer_id,
            is_group,
            sent,
            total,
        } => ClientEventDto {
            kind: "media_upload_progress".to_string(),
            peer_id: Some(peer_id),
            is_group: Some(is_group),
            message_json: Some(
                serde_json::json!({
                    "upload_id": upload_id,
                    "sent": sent,
                    "total": total,
                })
                .to_string(),
            ),
        },
    }
}
