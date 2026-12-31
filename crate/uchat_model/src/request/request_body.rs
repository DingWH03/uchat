use serde::{Deserialize, Serialize};
use utoipa::{IntoParams, ToSchema};

#[derive(Debug, Serialize, Deserialize, ToSchema)]
pub struct RegisterRequest {
    pub username: String,
    pub password: String,
}

#[derive(Debug, Serialize, Deserialize, ToSchema)]
pub struct PasswordRequest {
    pub user_id: u32,
    pub old_password: String,
    pub new_password: String,
}

#[derive(Debug, Serialize, Deserialize, ToSchema)]
pub struct LoginRequest {
    pub userid: u32,
    pub password: String,
}

#[derive(Debug, Serialize, Deserialize, IntoParams, ToSchema)]
pub struct FriendRequest {
    pub id: u32,
}

#[derive(Debug, Serialize, Deserialize, IntoParams, ToSchema)]
pub struct GroupRequest {
    pub id: u32,
}

#[derive(Debug, Serialize, Deserialize, ToSchema)]
pub struct CreateGroupRequest {
    pub group_name: String,
    pub members: Vec<u32>,
}

#[derive(Debug, Serialize, Deserialize, IntoParams)]
pub struct MessageRequest {
    pub id: u32,
    pub offset: u32,
}

#[derive(Debug, Serialize, Deserialize, ToSchema)]
pub struct UpdateUserRequest {
    pub username: String,
}

#[derive(Debug, Serialize, Deserialize, ToSchema)]
pub struct PatchUserRequest {
    pub username: Option<String>,
}

#[derive(Debug, Serialize, Deserialize, ToSchema)]
pub struct CheckStatusRequest {
    pub user_ids: Vec<u32>,
}

pub const DEFAULT_AFTER_LIMIT: u32 = 500;
pub const MAX_AFTER_LIMIT: u32 = 500;

#[derive(Debug, Serialize, Deserialize, IntoParams)]
pub struct AfterTimestampQuery {
    /// 上一批最后一条消息的时间戳（毫秒）
    pub timestamp: i64,
    /// 上一批最后一条消息的 message_id；与 timestamp 组成稳定 keyset 游标
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub after_id: Option<u64>,
    #[serde(default = "default_after_limit")]
    pub limit: u32,
}

fn default_after_limit() -> u32 {
    DEFAULT_AFTER_LIMIT
}

/// 将分页大小限制在 [1, MAX_AFTER_LIMIT] 范围内。
pub fn clamp_after_limit(limit: u32) -> u32 {
    limit.clamp(1, MAX_AFTER_LIMIT)
}

#[derive(Debug, Serialize, Deserialize, IntoParams)]
pub struct ConversationReadQuery {
    pub peer_id: u32,
    pub is_group: bool,
}

#[derive(Debug, Serialize, Deserialize, IntoParams, ToSchema)]
pub struct MessageChangeQuery {
    /// 上次同步到的变更时间戳（毫秒）；0 表示从最早变更开始
    pub since: i64,
    #[serde(default)]
    pub after_id: Option<u64>,
    #[serde(default)]
    pub after_group: Option<bool>,
    #[serde(default = "default_after_limit")]
    pub limit: u32,
}

#[derive(Debug, Serialize, Deserialize, ToSchema)]
pub struct PushTokenRequest {
    pub token: String,
    #[serde(default)]
    pub platform: Option<String>,
    /// 推送提供方：webhook / jpush；省略时使用服务端当前配置的 provider。
    #[serde(default)]
    pub provider: Option<String>,
}

#[derive(Debug, Serialize, Deserialize, IntoParams, ToSchema)]
pub struct GroupFilesQuery {
    pub id: u32,
    #[serde(default)]
    pub before_ts: Option<i64>,
    #[serde(default)]
    pub before_id: Option<u64>,
    #[serde(default = "default_files_limit")]
    pub limit: u32,
}

fn default_files_limit() -> u32 {
    50
}

#[derive(Debug, Serialize, Deserialize, ToSchema)]
pub struct GroupFileDeleteRequest {
    pub group_id: u32,
    pub message_id: u64,
}

#[derive(Debug, Serialize, Deserialize, IntoParams, ToSchema)]
pub struct MessageReactionQuery {
    pub message_id: u64,
    pub is_group: bool,
}

#[derive(Debug, Serialize, Deserialize, ToSchema)]
pub struct SetReactionRequest {
    pub message_id: u64,
    pub is_group: bool,
    pub emoji: String,
    pub enabled: bool,
}

#[derive(Debug, Serialize, Deserialize, IntoParams, ToSchema)]
pub struct ConversationReactionsQuery {
    pub peer_id: u32,
    pub is_group: bool,
}

#[derive(Debug, Serialize, Deserialize, ToSchema)]
pub struct FavoriteMessageRequest {
    pub message_id: u64,
    pub is_group: bool,
    pub favorite: bool,
}

#[derive(Debug, Serialize, Deserialize, IntoParams, ToSchema)]
pub struct FavoritesQuery {
    #[serde(default)]
    pub before_ts: Option<i64>,
    #[serde(default)]
    pub before_id: Option<u64>,
    #[serde(default = "default_files_limit")]
    pub limit: u32,
}

#[derive(Debug, Serialize, Deserialize, ToSchema)]
pub struct PinMessageRequest {
    pub message_id: u64,
    pub is_group: bool,
    pub pinned: bool,
}

#[derive(Debug, Serialize, Deserialize, IntoParams, ToSchema)]
pub struct PinnedMessagesQuery {
    pub peer_id: u32,
    pub is_group: bool,
}

#[derive(Debug, Clone, Serialize, Deserialize, ToSchema)]
pub struct ForwardTarget {
    pub peer_id: u32,
    pub is_group: bool,
}

#[derive(Debug, Clone, Serialize, Deserialize, ToSchema)]
pub struct ForwardMessageItem {
    pub message_id: u64,
    pub is_group: bool,
}

#[derive(Debug, Serialize, Deserialize, ToSchema)]
pub struct ForwardMessagesRequest {
    pub messages: Vec<ForwardMessageItem>,
    pub targets: Vec<ForwardTarget>,
}

#[derive(Debug, Serialize, Deserialize, IntoParams, ToSchema)]
pub struct ServerSearchQuery {
    pub peer_id: u32,
    pub is_group: bool,
    pub q: String,
    #[serde(default)]
    pub before_ts: Option<i64>,
    #[serde(default)]
    pub before_id: Option<u64>,
    #[serde(default = "default_search_limit")]
    pub limit: u32,
}

fn default_search_limit() -> u32 {
    50
}

pub fn clamp_search_limit(limit: u32) -> u32 {
    limit.clamp(1, 100)
}

#[derive(Debug, Serialize, Deserialize, ToSchema)]
pub struct UpdateNotificationSettingsRequest {
    pub push_enabled: bool,
    #[serde(default)]
    pub dnd_until: Option<i64>,
    #[serde(default)]
    pub notify_private: Option<bool>,
    #[serde(default)]
    pub notify_group: Option<bool>,
    #[serde(default)]
    pub quiet_start_minute: Option<u32>,
    #[serde(default)]
    pub quiet_end_minute: Option<u32>,
    #[serde(default)]
    pub timezone_offset_minutes: Option<i32>,
}

#[derive(Debug, Serialize, Deserialize, ToSchema)]
pub struct ConversationMuteRequest {
    pub peer_id: u32,
    pub is_group: bool,
    pub muted: bool,
    #[serde(default)]
    pub muted_until: Option<i64>,
}

#[derive(Debug, Serialize, Deserialize, ToSchema)]
pub struct SessionRevokeRequest {
    pub session_key: String,
}

#[derive(Debug, Serialize, Deserialize, ToSchema)]
pub struct MediaUploadTicketRequest {
    pub peer_id: u32,
    pub is_group: bool,
    pub file_name: String,
    pub size: u64,
}

#[derive(Debug, Serialize, Deserialize, ToSchema)]
pub struct MediaCommitRequest {
    pub peer_id: u32,
    pub is_group: bool,
    pub file_name: String,
    pub object_path: String,
}

#[derive(Debug, Serialize, Deserialize, IntoParams, ToSchema)]
pub struct GlobalSearchQuery {
    pub q: String,
    #[serde(default)]
    pub before_ts: Option<i64>,
    #[serde(default)]
    pub before_id: Option<u64>,
    #[serde(default)]
    pub before_group: Option<bool>,
    #[serde(default = "default_search_limit")]
    pub limit: u32,
}

#[derive(Debug, Serialize, Deserialize, IntoParams, ToSchema)]
pub struct ExportMessagesQuery {
    pub peer_id: u32,
    pub is_group: bool,
    #[serde(default)]
    pub before_ts: Option<i64>,
    #[serde(default)]
    pub before_id: Option<u64>,
    #[serde(default = "default_files_limit")]
    pub limit: u32,
}
