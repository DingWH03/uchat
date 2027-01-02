use serde::{Deserialize, Serialize};
#[cfg(any(feature = "mysql", feature = "postgres"))]
use sqlx::Type;
use std::{
    fmt::{self},
    str::FromStr,
};
use utoipa::{IntoParams, ToSchema};

pub type UserId = u32;
pub type GroupId = u32;
pub type MessageId = u64;
pub type EventId = u64;
pub type Ver = u32;
pub type Timestamp = i64;

#[derive(Debug, Clone, Serialize, Deserialize, ToSchema)]
pub struct UserSimpleInfo {
    pub user_id: UserId,
    pub username: String,
    pub avatar_url: String,
}

#[derive(Debug, Clone, Serialize, Deserialize, ToSchema)]
pub struct ManagerUserSimpleInfo {
    pub user_id: UserId,
    pub username: String,
    pub role: RoleType,
}

#[derive(Debug, Clone, Serialize, Deserialize, ToSchema)]
pub struct UserDetailedInfo {
    pub user_id: UserId,
    pub username: String,
    pub role: RoleType,
    pub avatar_url: Option<String>,
}

#[derive(Debug, Clone, Serialize, Deserialize, ToSchema)]
pub struct UserSimpleInfoWithStatus {
    pub base: UserSimpleInfo,
    pub online: bool,
}

#[derive(Debug, Clone, Serialize, Deserialize, ToSchema)]
pub struct GroupSimpleInfo {
    pub group_id: GroupId,
    pub title: String,
}

#[derive(Debug, Clone, Serialize, Deserialize, ToSchema)]
pub struct GroupDetailedInfo {
    pub group_id: GroupId,
    pub title: String,
    #[serde(default)]
    pub announcement: String,
    #[serde(default)]
    pub mute_all: bool,
    /// 群成员人数（非群成员预览时也会返回）。
    #[serde(default)]
    pub member_count: u32,
}

#[derive(Debug, Clone, Serialize, Deserialize, ToSchema)]
pub struct SessionMessage {
    pub message_id: MessageId,
    pub message_type: MessageType,
    pub sender_id: UserId,
    pub message: String,
    pub timestamp: Timestamp,
    /// 被回复消息的 ID（无则为 None）。
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub reply_to_message_id: Option<MessageId>,
    /// 被 @ 提及的群成员 ID 列表（仅群聊使用）。
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub mentions: Vec<UserId>,
}

#[derive(Debug, Clone, Serialize, Deserialize, ToSchema)]
#[cfg_attr(any(feature = "mysql", feature = "postgres"), derive(sqlx::FromRow))]
pub struct GroupSessionMessage {
    pub message_id: MessageId,
    pub message_type: MessageType,
    pub group_id: GroupId,
    pub sender_id: UserId,
    pub timestamp: Timestamp,
    pub message: String,
}

/// 用于manager后台获取消息
#[derive(Debug, Clone, Serialize, Deserialize, ToSchema)]
#[cfg_attr(any(feature = "mysql", feature = "postgres"), derive(sqlx::FromRow))]
pub struct PreviewPrivateMessage {
    pub id: MessageId,
    pub sender_id: UserId,
    pub sender_username: String,
    pub receiver_id: UserId,
    pub receiver_username: String,
    pub message_type: MessageType,
    pub message_preview: String,
    pub timestamp: Timestamp,
}

#[derive(Debug, Clone, Serialize, Deserialize, ToSchema)]
#[cfg_attr(any(feature = "mysql", feature = "postgres"), derive(sqlx::FromRow))]
pub struct FullPrivateMessage {
    pub id: MessageId,
    pub sender_id: UserId,
    pub sender_username: String,
    pub receiver_id: UserId,
    pub receiver_username: String,
    pub message_type: MessageType,
    pub message: String,
    pub timestamp: Timestamp,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, ToSchema)]
#[cfg_attr(any(feature = "mysql", feature = "postgres"), derive(Type))]
#[cfg_attr(feature = "mysql", sqlx(type_name = "ENUM", rename_all = "lowercase"))]
#[cfg_attr(
    feature = "postgres",
    sqlx(type_name = "role_type", rename_all = "lowercase")
)]
#[serde(rename_all = "PascalCase")]
pub enum RoleType {
    #[cfg_attr(any(feature = "mysql", feature = "postgres"), sqlx(rename = "user"))]
    User,
    #[cfg_attr(any(feature = "mysql", feature = "postgres"), sqlx(rename = "admin"))]
    Admin,
    #[cfg_attr(any(feature = "mysql", feature = "postgres"), sqlx(rename = "invalid"))]
    Invalid,
}

impl FromStr for RoleType {
    type Err = ();

    fn from_str(s: &str) -> Result<Self, Self::Err> {
        match s {
            "user" => Ok(RoleType::User),
            "admin" => Ok(RoleType::Admin),
            "invalid" => Ok(RoleType::Invalid),
            _ => Err(()),
        }
    }
}

impl fmt::Display for RoleType {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        let s = match self {
            RoleType::Admin => "admin",
            RoleType::User => "user",
            RoleType::Invalid => "invalid",
        };
        write!(f, "{}", s)
    }
}

impl RoleType {
    pub fn is_admin(&self) -> bool {
        matches!(self, RoleType::Admin)
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, ToSchema)]
#[cfg_attr(any(feature = "mysql", feature = "postgres"), derive(Type))]
#[cfg_attr(feature = "mysql", sqlx(type_name = "text"))]
#[cfg_attr(feature = "postgres", sqlx(type_name = "message_type"))]
#[cfg_attr(
    any(feature = "mysql", feature = "postgres"),
    sqlx(rename_all = "lowercase")
)]
pub enum MessageType {
    #[serde(rename = "text")]
    #[cfg_attr(any(feature = "mysql", feature = "postgres"), sqlx(rename = "text"))]
    Text,
    #[serde(rename = "image")]
    #[cfg_attr(any(feature = "mysql", feature = "postgres"), sqlx(rename = "image"))]
    Image,
    #[serde(rename = "file")]
    #[cfg_attr(any(feature = "mysql", feature = "postgres"), sqlx(rename = "file"))]
    File,
    #[serde(rename = "video")]
    #[cfg_attr(any(feature = "mysql", feature = "postgres"), sqlx(rename = "video"))]
    Video,
    #[serde(rename = "audio")]
    #[cfg_attr(any(feature = "mysql", feature = "postgres"), sqlx(rename = "audio"))]
    Audio,
}

impl FromStr for MessageType {
    type Err = ();

    fn from_str(input: &str) -> Result<Self, Self::Err> {
        match input {
            "text" => Ok(MessageType::Text),
            "image" => Ok(MessageType::Image),
            "file" => Ok(MessageType::File),
            "video" => Ok(MessageType::Video),
            "audio" => Ok(MessageType::Audio),
            _ => Err(()),
        }
    }
}

impl MessageType {
    pub fn to_u8(self) -> u8 {
        match self {
            MessageType::Text => 0,
            MessageType::Image => 1,
            MessageType::File => 2,
            MessageType::Video => 3,
            MessageType::Audio => 4,
        }
    }

    pub fn from_u8(value: u8) -> Option<Self> {
        match value {
            0 => Some(MessageType::Text),
            1 => Some(MessageType::Image),
            2 => Some(MessageType::File),
            3 => Some(MessageType::Video),
            4 => Some(MessageType::Audio),
            _ => None,
        }
    }
}

impl fmt::Display for MessageType {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        let s = match self {
            MessageType::Text => "text",
            MessageType::Image => "image",
            MessageType::File => "file",
            MessageType::Video => "video",
            MessageType::Audio => "audio",
        };
        write!(f, "{}", s)
    }
}

#[derive(Debug, Clone, Serialize, Deserialize, ToSchema)]
pub struct Empty;

#[derive(Debug, Clone, Serialize, Deserialize, ToSchema)]
pub struct UpdateTimestamps {
    pub friends_updated_at: Timestamp,
    pub groups_updated_at: Timestamp,
}

#[derive(Debug, Clone, Serialize, Deserialize, ToSchema)]
pub struct ContactList {
    pub friends: Vec<UserSimpleInfo>,
    pub groups: Vec<GroupSimpleInfo>,
}

#[derive(Debug, Clone, Serialize, Deserialize, ToSchema)]
pub struct UserStatus {
    pub user_id: UserId,
    pub online: bool,
}

#[derive(Debug, Clone, Serialize, Deserialize, ToSchema)]
pub struct IdMessagePair {
    pub id: u32,
    pub message: SessionMessage,
}

#[derive(Debug, Clone, Serialize, Deserialize, ToSchema)]
pub struct FriendRequestInfo {
    pub from_user_id: UserId,
    pub username: String,
    pub avatar_url: String,
}

/// 好友申请概览中的单条记录（待处理收到/发出或历史记录）。
#[derive(Debug, Clone, Serialize, Deserialize, ToSchema)]
pub struct FriendRequestRecord {
    /// 对方用户 ID（收到的申请为 from_user_id，发出的申请为 to_user_id）。
    pub user_id: UserId,
    pub username: String,
    pub avatar_url: String,
    /// 方向：incoming（收到）/ outgoing（发出）
    pub direction: String,
    /// 状态：pending / accepted / rejected
    pub status: String,
    /// 申请创建时间（毫秒时间戳）
    #[serde(default)]
    pub created_at: Timestamp,
    /// 处理时间（毫秒时间戳，仅历史记录）
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub handled_at: Option<Timestamp>,
}

/// 好友申请完整概览：待处理收到、待处理发出与历史记录。
#[derive(Debug, Clone, Serialize, Deserialize, ToSchema)]
pub struct FriendRequestOverview {
    pub incoming: Vec<FriendRequestRecord>,
    pub outgoing: Vec<FriendRequestRecord>,
    pub history: Vec<FriendRequestRecord>,
}

#[derive(Debug, Clone, Serialize, Deserialize, ToSchema)]
pub struct GroupMemberInfo {
    pub user_id: UserId,
    pub username: String,
    pub avatar_url: String,
    pub role: String,
    /// 被禁言截止时间（毫秒时间戳）；None 表示未被禁言。
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub muted_until: Option<Timestamp>,
}

#[derive(Debug, Clone, Serialize, Deserialize, ToSchema)]
pub struct GroupRoleUpdate {
    pub group_id: GroupId,
    pub user_id: UserId,
    pub role: String,
}

#[derive(Debug, Clone, Serialize, Deserialize, ToSchema)]
pub struct GroupMemberRemoval {
    pub group_id: GroupId,
    pub user_id: UserId,
}

#[derive(Debug, Clone, Serialize, Deserialize, ToSchema)]
pub struct GroupNameUpdate {
    pub group_id: GroupId,
    pub title: String,
}

#[derive(Debug, Clone, Serialize, Deserialize, ToSchema)]
pub struct GroupAnnouncementUpdate {
    pub group_id: GroupId,
    pub announcement: String,
}

#[derive(Debug, Clone, Serialize, Deserialize, ToSchema)]
pub struct GroupJoinRequestInfo {
    pub user_id: UserId,
    pub username: String,
    pub avatar_url: String,
    pub created_at: Timestamp,
}

#[derive(Debug, Clone, Serialize, Deserialize, ToSchema)]
pub struct GroupJoinRequestReview {
    pub group_id: GroupId,
    pub user_id: UserId,
    pub approve: bool,
}

#[derive(Debug, Clone, Serialize, Deserialize, ToSchema)]
pub struct GroupMuteMemberRequest {
    pub group_id: GroupId,
    pub user_id: UserId,
    /// 禁言秒数；None 或 0 表示解除禁言
    #[serde(default)]
    pub mute_seconds: Option<u64>,
}

#[derive(Debug, Clone, Serialize, Deserialize, ToSchema)]
pub struct GroupMuteAllRequest {
    pub group_id: GroupId,
    pub muted: bool,
}

#[derive(Debug, Clone, Serialize, Deserialize, ToSchema)]
pub struct GroupFileInfo {
    pub message_id: MessageId,
    pub group_id: GroupId,
    pub sender_id: UserId,
    pub sender_username: String,
    pub message_type: MessageType,
    pub url: String,
    pub file_name: String,
    pub timestamp: Timestamp,
}

#[derive(Debug, Clone, Serialize, Deserialize, ToSchema)]
pub struct ReactionGroup {
    pub emoji: String,
    pub user_ids: Vec<UserId>,
}

#[derive(Debug, Clone, Serialize, Deserialize, ToSchema)]
pub struct MessageReactionUpdate {
    pub message_id: MessageId,
    pub is_group: bool,
    pub reactions: Vec<ReactionGroup>,
}

#[derive(Debug, Clone, Serialize, Deserialize, ToSchema)]
pub struct FavoriteMessage {
    pub message: SessionMessage,
    pub peer_id: u32,
    pub is_group: bool,
    pub favorited_at: Timestamp,
}

#[derive(Debug, Clone, Serialize, Deserialize, ToSchema)]
pub struct UserSessionInfo {
    pub session_key: String,
    pub created_at: Timestamp,
    pub ip: Option<String>,
    pub device: Option<String>,
    pub current: bool,
}

#[derive(Debug, Clone, Serialize, Deserialize, ToSchema)]
pub struct NotificationSettings {
    pub push_enabled: bool,
    #[serde(default)]
    pub dnd_until: Option<Timestamp>,
    #[serde(default = "default_true")]
    pub notify_private: bool,
    #[serde(default = "default_true")]
    pub notify_group: bool,
    /// 静默时段开始（本地时间当天分钟数 0..1440）
    #[serde(default)]
    pub quiet_start_minute: Option<u32>,
    /// 静默时段结束（本地时间当天分钟数 0..1440，支持跨午夜）
    #[serde(default)]
    pub quiet_end_minute: Option<u32>,
    /// 用户所在时区相对 UTC 的分钟偏移（东八区 = 480）
    #[serde(default)]
    pub timezone_offset_minutes: i32,
}

fn default_true() -> bool {
    true
}

impl Default for NotificationSettings {
    fn default() -> Self {
        Self {
            push_enabled: true,
            dnd_until: None,
            notify_private: true,
            notify_group: true,
            quiet_start_minute: None,
            quiet_end_minute: None,
            timezone_offset_minutes: 0,
        }
    }
}

#[derive(Debug, Clone, Serialize, Deserialize, ToSchema)]
pub struct ConversationMuteInfo {
    pub peer_id: u32,
    pub is_group: bool,
    pub muted: bool,
    #[serde(default)]
    pub muted_until: Option<Timestamp>,
}

#[derive(Debug, Clone, Serialize, Deserialize, ToSchema)]
pub struct MarkConversationRead {
    pub peer_id: u32,
    pub is_group: bool,
    pub message_id: MessageId,
    pub timestamp: Timestamp,
}

#[derive(Debug, Clone, Serialize, Deserialize, ToSchema)]
pub struct ConversationReadCursor {
    pub peer_id: u32,
    pub is_group: bool,
    pub last_read_message_id: MessageId,
    pub last_read_timestamp: Timestamp,
}

#[derive(Debug, Clone, Serialize, Deserialize, ToSchema)]
pub struct PreviewGroupMessage {
    pub id: MessageId,
    pub group_id: GroupId,
    pub group_name: String,
    pub sender_id: UserId,
    pub sender_username: String,
    pub message_type: MessageType,
    pub message_preview: String,
    pub timestamp: Timestamp,
}

#[derive(Debug, Clone, Serialize, Deserialize, ToSchema)]
pub struct FullGroupMessage {
    pub id: MessageId,
    pub group_id: GroupId,
    pub group_name: String,
    pub sender_id: UserId,
    pub sender_username: String,
    pub message_type: MessageType,
    pub message: String,
    pub timestamp: Timestamp,
}

/// 消息元信息（编辑/撤回权限校验与广播路由使用）。
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct MessageMeta {
    pub message_id: MessageId,
    pub sender_id: UserId,
    pub peer_id: u32,
    pub message_type: MessageType,
    pub timestamp: Timestamp,
    #[serde(default)]
    pub message: String,
}

/// 离线变更同步项：包含被编辑/撤回或新写入的消息变更，用于客户端增量补偿。
#[derive(Debug, Clone, Serialize, Deserialize, ToSchema)]
pub struct MessageChange {
    pub peer_id: u32,
    pub is_group: bool,
    pub updated_at: Timestamp,
    pub message: SessionMessage,
}

#[derive(Debug, Clone, Serialize, Deserialize, ToSchema)]
pub struct MediaUploadHeader {
    pub name: String,
    pub value: String,
}

#[derive(Debug, Clone, Serialize, Deserialize, ToSchema)]
pub struct MediaUploadTicket {
    pub direct: bool,
    #[serde(default)]
    pub upload_url: Option<String>,
    #[serde(default)]
    pub method: Option<String>,
    #[serde(default)]
    pub headers: Vec<MediaUploadHeader>,
    pub object_path: String,
    pub public_url: String,
    pub content_type: String,
}

#[derive(Debug, Clone, Serialize, Deserialize, ToSchema)]
pub struct GlobalSearchHit {
    pub peer_id: u32,
    pub is_group: bool,
    pub message: SessionMessage,
}

#[derive(Debug, Clone, Serialize, Deserialize, ToSchema)]
pub struct PushDeadLetterInfo {
    pub id: u64,
    pub original_id: u64,
    pub user_id: u32,
    pub payload: String,
    pub attempts: u32,
    pub last_error: Option<String>,
    pub failed_at: i64,
}

#[derive(Debug, Serialize, Deserialize, IntoParams, ToSchema)]
pub struct DeadLetterQuery {
    #[serde(default)]
    pub limit: Option<u32>,
    #[serde(default)]
    pub offset: Option<u32>,
}

#[derive(Debug, Serialize, Deserialize, IntoParams, ToSchema)]
pub struct DeadLetterIdQuery {
    pub id: u64,
}

#[derive(Debug, Clone, Serialize, Deserialize, ToSchema)]
pub struct AuditLogEntry {
    pub id: u64,
    pub actor_id: Option<u32>,
    pub action: String,
    pub target: String,
    pub detail: String,
    pub created_at: i64,
}

#[derive(Debug, Serialize, Deserialize, IntoParams, ToSchema)]
pub struct AuditLogQuery {
    #[serde(default)]
    pub limit: Option<u32>,
    #[serde(default)]
    pub offset: Option<u32>,
    #[serde(default)]
    pub action: Option<String>,
}

/// 服务端版本与客户端兼容性信息（公开接口 `/meta/version`）。
#[derive(Debug, Clone, Serialize, Deserialize, ToSchema)]
pub struct VersionInfo {
    pub server_version: String,
    pub protocol_version: u8,
    pub min_protocol_version: u8,
    pub min_client_version: String,
    pub db_schema_version: u32,
    pub upgrade_url: String,
}
