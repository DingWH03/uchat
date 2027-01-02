pub mod error;
pub mod factory;
pub mod migrations;
#[cfg(feature = "mysql")]
mod mysql;
#[cfg(feature = "postgres")]
mod postgresql;
use std::collections::HashMap;

use anyhow::Result;
use async_trait::async_trait;

use crate::db::error::DBError;

#[derive(Debug, Clone)]
pub struct PushOutboxEntry {
    pub id: u64,
    pub user_id: u32,
    pub payload: String,
    pub attempts: u32,
}

use uchat_model::{
    ConversationMuteInfo, ConversationReadCursor, FavoriteMessage, FriendRequestInfo,
    FriendRequestRecord, FullGroupMessage, FullPrivateMessage, GlobalSearchHit, GroupDetailedInfo,
    GroupFileInfo, GroupJoinRequestInfo, GroupMemberInfo, GroupSimpleInfo, IdMessagePair,
    ManagerUserSimpleInfo, MessageChange, MessageMeta, MessageReactionUpdate, MessageType,
    NotificationSettings, PreviewPrivateMessage, ReactionGroup, RoleType, SessionMessage,
    UpdateTimestamps, UserDetailedInfo, UserSimpleInfo,
    request::{PatchUserRequest, UpdateUserRequest},
};

#[async_trait]
pub trait InitDB: Send + Sync {
    /// 初始化（构造函数一般在实现结构体中写，这里可选）
    async fn init(database_url: &str) -> Result<Self>
    where
        Self: Sized;
    /// 健康检查（SELECT 1）
    async fn health_check(&self) -> Result<(), DBError>;
}

#[async_trait]
pub trait UserDB: Send + Sync {
    /// 查询用户密码哈希
    async fn get_password_hash(&self, id: u32) -> Result<String, DBError>;
    /// 查询用户密码哈希以及role
    async fn get_user_password_and_role(&self, user_id: u32)
    -> Result<(String, RoleType), DBError>;
    /// 更新用户密码
    async fn update_password(&self, id: u32, new_password_hash: &str) -> Result<(), DBError>;
    /// 获取用户的好友和群组更新时间（返回时间戳，单位：秒）
    async fn get_update_timestamps(&self, id: u32) -> Result<UpdateTimestamps, DBError>;
    /// 创建新用户
    async fn new_user(&self, username: &str, password_hash: &str) -> Result<u32, DBError>;
    /// 删除用户
    async fn delete_user(&self, id: u32) -> Result<(), DBError>;
    /// 完整更新用户信息
    async fn update_user_info_full(
        &self,
        id: u32,
        update: UpdateUserRequest,
    ) -> Result<(), DBError>;
    /// 部分更新用户信息
    async fn update_user_info_partial(
        &self,
        id: u32,
        patch: PatchUserRequest,
    ) -> Result<(), DBError>;
    async fn update_user_avatar(&self, id: u32, avatar_url: &str) -> Result<(), DBError>;
    /// 用户资料变化后推进其好友与同群成员的联系人更新时间戳。
    async fn bump_contacts_for_profile_update(&self, id: u32) -> Result<(), DBError>;
    /// 根据id查找用户详细信息
    async fn get_userinfo(&self, id: u32) -> Result<Option<UserDetailedInfo>, DBError>;
    // 设置UserDetailedInfo用户信息，当前用户信息较少，以后会考虑单独设置某一部分，例如个性签名，头像等
    // async fn set_userinfo(&self, id: u32, userinfo: UserDetailedInfo) -> Result<()>;
}

#[async_trait]
pub trait FriendDB: Send + Sync {
    /// 根据user_id🔍好友列表，一般是自己查找自己的好友列表
    async fn get_friends(&self, user_id: u32) -> Result<Vec<UserSimpleInfo>, DBError>;

    /// 删除好友
    async fn delete_friendship(&self, user_id: u32, friend_id: u32) -> Result<(), DBError>;
    /// 是否已经是好友
    async fn are_friends(&self, user_id: u32, friend_id: u32) -> Result<bool, DBError>;
    /// 是否存在待处理好友申请（from -> to）
    async fn has_friend_request(&self, from_user_id: u32, to_user_id: u32)
    -> Result<bool, DBError>;
    /// 创建好友申请；若存在反向申请由业务层决定直接接受
    async fn create_friend_request(
        &self,
        from_user_id: u32,
        to_user_id: u32,
    ) -> Result<(), DBError>;
    /// 查询收到的好友申请
    async fn get_friend_requests(&self, user_id: u32) -> Result<Vec<FriendRequestInfo>, DBError>;
    /// 查询收到的待处理好友申请（带时间/方向/状态）。
    async fn get_incoming_friend_request_records(
        &self,
        user_id: u32,
    ) -> Result<Vec<FriendRequestRecord>, DBError> {
        let list = self.get_friend_requests(user_id).await?;
        Ok(list
            .into_iter()
            .map(|r| FriendRequestRecord {
                user_id: r.from_user_id,
                username: r.username,
                avatar_url: r.avatar_url,
                direction: "incoming".to_string(),
                status: "pending".to_string(),
                created_at: 0,
                handled_at: None,
            })
            .collect())
    }
    /// 查询发出的待处理好友申请。
    async fn get_outgoing_friend_request_records(
        &self,
        _user_id: u32,
    ) -> Result<Vec<FriendRequestRecord>, DBError> {
        Ok(Vec::new())
    }
    /// 查询好友申请历史记录（已同意/已拒绝）。
    async fn get_friend_request_history(
        &self,
        _user_id: u32,
    ) -> Result<Vec<FriendRequestRecord>, DBError> {
        Ok(Vec::new())
    }
    /// 同意好友申请（to_user_id 同意 from_user_id）
    async fn accept_friend_request(&self, user_id: u32, from_user_id: u32) -> Result<(), DBError>;
    /// 拒绝好友申请
    async fn reject_friend_request(&self, user_id: u32, from_user_id: u32) -> Result<(), DBError>;
}

#[async_trait]
pub trait GroupDB: Send + Sync {
    /// 根据user_id🔍群组列表，一般是自己查找自己的群组列表
    async fn get_groups(&self, user_id: u32) -> Result<Vec<GroupSimpleInfo>, DBError>;
    /// 根据group_id获取群聊详细信息
    async fn get_groupinfo(&self, group_id: u32) -> Result<Option<GroupDetailedInfo>, DBError>;
    /// 根据group_id🔍群组成员列表
    async fn get_group_members(&self, group_id: u32) -> Result<Vec<UserSimpleInfo>, DBError>;
    /// 创建群组
    async fn create_group(
        &self,
        user_id: u32,
        group_name: &str,
        members: Vec<u32>,
    ) -> Result<u32, DBError>;
    /// 添加群组成员，user_id是发送者的id，group_id是接收者的id
    async fn join_group(&self, user_id: u32, group_id: u32) -> Result<(), DBError>;
    /// 退出群聊
    async fn leave_group(&self, user_id: u32, group_id: u32) -> Result<(), DBError>;
    /// 查询群成员角色 (owner/admin/member)
    async fn get_group_member_role(
        &self,
        group_id: u32,
        user_id: u32,
    ) -> Result<Option<String>, DBError>;
    /// 群成员及角色列表
    async fn get_group_members_with_roles(
        &self,
        group_id: u32,
    ) -> Result<Vec<GroupMemberInfo>, DBError>;
    /// 修改群名称
    async fn update_group_name(&self, group_id: u32, title: &str) -> Result<(), DBError>;
    /// 修改群公告
    async fn update_group_announcement(
        &self,
        _group_id: u32,
        _announcement: &str,
    ) -> Result<(), DBError> {
        Err(DBError::NotFound)
    }
    /// 提交群加入申请（已存在时保持幂等）
    async fn create_group_join_request(
        &self,
        _group_id: u32,
        _user_id: u32,
    ) -> Result<(), DBError> {
        Err(DBError::NotFound)
    }
    /// 查询群待审批加入申请
    async fn get_group_join_requests(
        &self,
        _group_id: u32,
    ) -> Result<Vec<GroupJoinRequestInfo>, DBError> {
        Ok(Vec::new())
    }
    /// 审批群加入申请；approve=false 表示拒绝并删除申请
    async fn review_group_join_request(
        &self,
        _group_id: u32,
        _user_id: u32,
        _approve: bool,
    ) -> Result<(), DBError> {
        Err(DBError::NotFound)
    }
    /// 移除群成员
    async fn remove_group_member(&self, group_id: u32, user_id: u32) -> Result<(), DBError>;
    /// 设置群成员角色
    async fn set_group_member_role(
        &self,
        group_id: u32,
        user_id: u32,
        role: &str,
    ) -> Result<(), DBError>;
    /// 设置全员禁言
    async fn set_group_mute_all(&self, _group_id: u32, _muted: bool) -> Result<(), DBError> {
        Err(DBError::NotFound)
    }
    /// 设置群成员禁言截止时间（None 或 0 表示解除禁言）
    async fn set_group_member_mute(
        &self,
        _group_id: u32,
        _user_id: u32,
        _muted_until: Option<i64>,
    ) -> Result<(), DBError> {
        Err(DBError::NotFound)
    }
    /// 查询群成员禁言截止时间；外层 None 表示不是群成员
    async fn get_group_member_mute(
        &self,
        _group_id: u32,
        _user_id: u32,
    ) -> Result<Option<Option<i64>>, DBError> {
        Ok(None)
    }
    /// 群文件/媒体列表（按消息时间倒序 keyset 分页）
    async fn get_group_files(
        &self,
        _group_id: u32,
        _before_ts: Option<i64>,
        _before_id: Option<u64>,
        _limit: u32,
    ) -> Result<Vec<GroupFileInfo>, DBError> {
        Ok(Vec::new())
    }
}

#[async_trait]
pub trait MessageDB: Send + Sync {
    /// 添加私聊信息聊天记录，返回消息的timestamp和message_id
    async fn add_message(
        &self,
        sender: u32,
        receiver: u32,
        message_type: MessageType,
        message: &str,
    ) -> Result<(i64, u64), DBError>;
    /// 添加群聊信息聊天记录，返回消息的timestamp和message_id
    async fn add_group_message(
        &self,
        group_id: u32,
        sender: u32,
        message_type: MessageType,
        message: &str,
    ) -> Result<(i64, u64), DBError>;
    /// 获取私聊聊天记录
    /// 返回值为元组，元组的第一个元素是发送者的id，第二个元素是timestap，第三个元素是消息内容
    /// offset是消息分组，一组消息30条，0代表最近的30条，1代表30-60条，以此类推
    async fn get_messages(
        &self,
        sender: u32,
        receiver: u32,
        offset: u32,
    ) -> Result<Vec<SessionMessage>, DBError>;
    /// 获取群聊聊天记录
    /// 返回值为元组，元组的第一个元素是发送者的id，第二个元素是timestap，第三个元素是消息内容
    /// offset是消息分组，一组消息30条，0代表最近的30条，1代表30-60条，以此类推
    async fn get_group_messages(
        &self,
        group_id: u32,
        offset: u32,
    ) -> Result<Vec<SessionMessage>, DBError>;
    /// 获取某群聊最新一条消息时间戳
    async fn get_latest_timestamp_of_group(&self, group_id: u32) -> Result<Option<i64>, DBError>;
    /// 用户加入群聊的所有的群消息最后的时间戳
    async fn get_latest_timestamps_of_all_groups(
        &self,
        user_id: u32,
    ) -> Result<HashMap<u32, i64>, DBError>;
    /// 当前用户所有群聊中最新的一条消息的时间戳（全局最大）
    async fn get_latest_timestamp_of_all_group_messages(
        &self,
        user_id: u32,
    ) -> Result<Option<i64>, DBError>;
    /// 某个群某时间之后的消息
    async fn get_group_messages_after_timestamp(
        &self,
        group_id: u32,
        after: i64,
        after_id: Option<u64>,
        limit: u32,
    ) -> Result<Vec<SessionMessage>, DBError>;
    // 当前用户所有群某时间之后的消息
    async fn get_all_group_messages_after_timestamp(
        &self,
        user_id: u32,
        after: i64,
        after_id: Option<u64>,
        limit: u32,
    ) -> Result<Vec<IdMessagePair>, DBError>;
    /// 获取与某个用户的最后一条私聊消息时间戳
    async fn get_latest_timestamp_with_user(
        &self,
        user1_id: u32,
        user2_id: u32,
    ) -> Result<Option<i64>, DBError>;
    /// 获取当前用户所有私聊会话的最后时间戳（按对方用户 ID 映射）
    async fn get_latest_timestamps_of_all_private_chats(
        &self,
        user_id: u32,
    ) -> Result<HashMap<u32, i64>, DBError>;
    /// 获取当前用户所有私聊中最新的一条消息时间戳（全局最大）
    async fn get_latest_timestamp_of_all_private_messages(
        &self,
        user_id: u32,
    ) -> Result<Option<i64>, DBError>;
    /// 获取与某个用户某时间之后的聊天记录（时间递增）
    async fn get_private_messages_after_timestamp(
        &self,
        user1_id: u32,
        user2_id: u32,
        after: i64,
        after_id: Option<u64>,
        limit: u32,
    ) -> Result<Vec<SessionMessage>, DBError>;
    /// 获取所有私聊消息中某时间之后的所有聊天记录（带对方 ID）
    async fn get_all_private_messages_after_timestamp(
        &self,
        user_id: u32,
        after: i64,
        after_id: Option<u64>,
        limit: u32,
    ) -> Result<Vec<IdMessagePair>, DBError>;
    /// 更新会话已读游标（单调递增）
    async fn mark_conversation_read(
        &self,
        user_id: u32,
        peer_id: u32,
        is_group: bool,
        message_id: u64,
        timestamp: i64,
    ) -> Result<(), DBError>;
    /// 获取会话已读游标
    async fn get_conversation_read(
        &self,
        user_id: u32,
        peer_id: u32,
        is_group: bool,
    ) -> Result<Option<ConversationReadCursor>, DBError>;
    /// 获取消息元信息（用于编辑/撤回鉴权与广播路由）
    async fn get_message_meta(
        &self,
        message_id: u64,
        is_group: bool,
    ) -> Result<Option<MessageMeta>, DBError>;
    /// 更新消息正文（编辑/撤回），返回受影响行数
    async fn update_message_content(
        &self,
        message_id: u64,
        is_group: bool,
        content: &str,
        recalled: bool,
    ) -> Result<u64, DBError>;
    /// 幂等添加私聊消息：同一 sender/client_id 重复提交返回原消息且 is_new=false
    async fn add_message_idempotent(
        &self,
        sender: u32,
        receiver: u32,
        message_type: MessageType,
        message: &str,
        client_id: u64,
    ) -> Result<(i64, u64, bool), DBError>;
    /// 带回复/提及元数据的幂等消息写入（默认回退到不支持元数据的旧实现）。
    async fn add_message_idempotent_with_meta(
        &self,
        sender: u32,
        receiver: u32,
        message_type: MessageType,
        message: &str,
        client_id: u64,
        _reply_to_message_id: Option<u64>,
        _mentions: &[u32],
    ) -> Result<(i64, u64, bool), DBError> {
        self.add_message_idempotent(sender, receiver, message_type, message, client_id)
            .await
    }
    /// 幂等添加群聊消息
    async fn add_group_message_idempotent(
        &self,
        group_id: u32,
        sender: u32,
        message_type: MessageType,
        message: &str,
        client_id: u64,
    ) -> Result<(i64, u64, bool), DBError>;
    /// 带回复/@提及元数据的群聊幂等写入。
    async fn add_group_message_idempotent_with_meta(
        &self,
        group_id: u32,
        sender: u32,
        message_type: MessageType,
        message: &str,
        client_id: u64,
        _reply_to_message_id: Option<u64>,
        _mentions: &[u32],
    ) -> Result<(i64, u64, bool), DBError> {
        self.add_group_message_idempotent(group_id, sender, message_type, message, client_id)
            .await
    }
    /// 列出当前所有非文本消息引用的媒体 URL（用于孤儿媒体对象清理）。
    async fn list_media_urls(&self) -> Result<std::collections::HashSet<String>, DBError> {
        Err(DBError::Other("media cleanup unsupported".to_string()))
    }
    /// 获取指定用户可见的消息变更（私聊 + 所在群），按 (updated_at,id,is_group) 排序
    async fn get_message_changes(
        &self,
        user_id: u32,
        since: i64,
        after_id: u64,
        after_group: bool,
        limit: u32,
    ) -> Result<Vec<MessageChange>, DBError>;

    /// 设置/取消消息表情回应，返回该消息最新聚合后的 reactions。
    async fn set_message_reaction(
        &self,
        _user_id: u32,
        _message_id: u64,
        _is_group: bool,
        _emoji: &str,
        _enabled: bool,
    ) -> Result<Vec<ReactionGroup>, DBError> {
        Ok(Vec::new())
    }
    /// 获取单条消息的表情回应聚合。
    async fn get_message_reactions(
        &self,
        _message_id: u64,
        _is_group: bool,
    ) -> Result<Vec<ReactionGroup>, DBError> {
        Ok(Vec::new())
    }
    /// 列出会话内所有消息的表情回应（用于客户端首次加载/离线展示）。
    async fn list_conversation_reactions(
        &self,
        _user_id: u32,
        _peer_id: u32,
        _is_group: bool,
    ) -> Result<Vec<MessageReactionUpdate>, DBError> {
        Ok(Vec::new())
    }
    /// 收藏/取消收藏消息。
    async fn set_message_favorite(
        &self,
        _user_id: u32,
        _message_id: u64,
        _is_group: bool,
        _peer_id: u32,
        _favorite: bool,
        _now: i64,
    ) -> Result<(), DBError> {
        Err(DBError::NotFound)
    }
    /// 收藏列表（按收藏时间倒序 keyset 分页）。
    async fn list_message_favorites(
        &self,
        _user_id: u32,
        _before_ts: Option<i64>,
        _before_id: Option<u64>,
        _limit: u32,
    ) -> Result<Vec<FavoriteMessage>, DBError> {
        Ok(Vec::new())
    }
    /// 置顶/取消置顶会话内消息（每用户）。
    async fn set_message_pin(
        &self,
        _user_id: u32,
        _message_id: u64,
        _is_group: bool,
        _peer_id: u32,
        _pinned: bool,
        _now: i64,
    ) -> Result<(), DBError> {
        Err(DBError::NotFound)
    }
    /// 查询会话内置顶消息。
    async fn list_pinned_messages(
        &self,
        _user_id: u32,
        _peer_id: u32,
        _is_group: bool,
    ) -> Result<Vec<SessionMessage>, DBError> {
        Ok(Vec::new())
    }
    /// 会话内服务端关键字搜索（按时间倒序 keyset 分页）。
    async fn search_conversation_messages(
        &self,
        _user_id: u32,
        _peer_id: u32,
        _is_group: bool,
        _query: &str,
        _before_ts: Option<i64>,
        _before_id: Option<u64>,
        _limit: u32,
    ) -> Result<Vec<SessionMessage>, DBError> {
        Ok(Vec::new())
    }
    /// 全局服务端搜索（当前用户可见的私聊 + 所在群聊）。
    async fn search_global_messages(
        &self,
        _user_id: u32,
        _query: &str,
        _before_ts: Option<i64>,
        _before_id: Option<u64>,
        _before_group: Option<bool>,
        _limit: u32,
    ) -> Result<Vec<GlobalSearchHit>, DBError> {
        Ok(Vec::new())
    }
    /// 会话消息导出（按时间倒序 keyset 分页）。
    async fn export_conversation_messages(
        &self,
        _user_id: u32,
        _peer_id: u32,
        _is_group: bool,
        _before_ts: Option<i64>,
        _before_id: Option<u64>,
        _limit: u32,
    ) -> Result<Vec<SessionMessage>, DBError> {
        Ok(Vec::new())
    }
    /// 按保留策略把早于 cutoff 的消息批量迁移到归档表，返回 (私聊归档数, 群聊归档数)。
    async fn archive_messages_before(
        &self,
        _cutoff_ms: i64,
        _batch_size: u32,
    ) -> Result<(u64, u64), DBError> {
        Ok((0, 0))
    }
}

#[async_trait]
pub trait ManagerDB: Send + Sync {
    /// 获取所有用户数量(包括管理员和普通用户)
    async fn get_user_count(&self) -> Result<u32, DBError>;
    /// 获取所有的用户
    async fn get_all_user(&self) -> Result<Vec<ManagerUserSimpleInfo>, DBError>;
    /// 改变用户身份
    async fn change_user_role(&self, userid: u32, role: RoleType) -> Result<(), DBError>;
    /// 获取全服务器近N条聊天记录
    async fn get_recent_messages(
        &self,
        count: u32,
        offset: u32,
    ) -> Result<Vec<PreviewPrivateMessage>, DBError>;
    /// 获取某用户近N条聊天记录
    async fn get_user_recent_messages(
        &self,
        count: u32,
        offset: u32,
        user_id: u32,
    ) -> Result<Vec<PreviewPrivateMessage>, DBError>;
    /// 删除某条聊天记录
    async fn delete_private_message(&self, message_id: u64) -> Result<u64, DBError>;
    /// 获取一个私聊聊天记录
    async fn get_private_message(&self, message_id: u64) -> Result<FullPrivateMessage, DBError>;
    /// 获取全部群聊近期消息
    async fn get_recent_group_messages(
        &self,
        count: u32,
        offset: u32,
    ) -> Result<Vec<uchat_model::PreviewGroupMessage>, DBError>;
    /// 获取单条群聊消息
    async fn get_group_message(&self, message_id: u64) -> Result<FullGroupMessage, DBError>;
    /// 删除群聊消息，返回受影响行数
    async fn delete_group_message(&self, message_id: u64) -> Result<u64, DBError>;
    /// 写入敏感操作审计日志（默认无操作，兼容 MySQL）。
    async fn log_audit_event(
        &self,
        _actor_id: Option<u32>,
        _action: &str,
        _target: &str,
        _detail: &str,
    ) -> Result<(), DBError> {
        Ok(())
    }
    /// 查询审计日志（按时间倒序）。
    async fn list_audit_logs(
        &self,
        _limit: u32,
        _offset: u32,
        _action: Option<&str>,
    ) -> Result<Vec<uchat_model::AuditLogEntry>, DBError> {
        Ok(Vec::new())
    }
}

#[async_trait]
pub trait PushDB: Send + Sync {
    async fn register_push_token(
        &self,
        user_id: u32,
        token: &str,
        platform: &str,
        provider: &str,
    ) -> Result<(), DBError>;
    async fn delete_push_token(&self, user_id: u32, token: &str) -> Result<(), DBError>;
    async fn list_push_tokens(&self, user_id: u32, provider: &str) -> Result<Vec<String>, DBError>;
    async fn enqueue_push(&self, user_id: u32, payload: &str, now: i64) -> Result<(), DBError>;
    async fn list_due_pushes(&self, now: i64, limit: u32) -> Result<Vec<PushOutboxEntry>, DBError>;
    /// 多实例安全地领取到期推送任务并加租约；默认回退为无租约列表查询。
    async fn claim_due_pushes(
        &self,
        _worker_id: &str,
        now: i64,
        _lease_until: i64,
        limit: u32,
    ) -> Result<Vec<PushOutboxEntry>, DBError> {
        self.list_due_pushes(now, limit).await
    }
    /// 统计当前到期/积压推送数量（用于监控指标）。
    async fn count_pending_pushes(&self, _now: i64) -> Result<u64, DBError> {
        Ok(0)
    }
    async fn mark_push_delivered(&self, id: u64) -> Result<(), DBError>;
    async fn mark_push_failed(
        &self,
        id: u64,
        attempts: u32,
        next_attempt_at: i64,
        last_error: &str,
    ) -> Result<(), DBError>;
    async fn delete_push_entry(&self, id: u64) -> Result<(), DBError>;
    /// 将超过最大重试次数的推送移入死信表（默认实现仅删除 outbox 记录）。
    async fn dead_letter_push(
        &self,
        entry: &PushOutboxEntry,
        last_error: &str,
        failed_at: i64,
    ) -> Result<(), DBError> {
        let _ = (last_error, failed_at);
        self.delete_push_entry(entry.id).await
    }
    /// 查询死信数量（用于监控/排查）。
    async fn count_dead_letter_pushes(&self) -> Result<u64, DBError> {
        Ok(0)
    }
    /// 列出死信记录（按失败时间倒序）。
    async fn list_dead_letter_pushes(
        &self,
        _limit: u32,
        _offset: u32,
    ) -> Result<Vec<uchat_model::PushDeadLetterInfo>, DBError> {
        Ok(Vec::new())
    }
    /// 将死信重新入队（重置重试次数并删除死信记录）；返回是否找到。
    async fn retry_dead_letter_push(&self, _id: u64, _now: i64) -> Result<bool, DBError> {
        Ok(false)
    }
    /// 删除死信记录；返回是否找到。
    async fn delete_dead_letter_push(&self, _id: u64) -> Result<bool, DBError> {
        Ok(false)
    }
    /// 获取通知设置。
    async fn get_notification_settings(
        &self,
        _user_id: u32,
    ) -> Result<NotificationSettings, DBError> {
        Ok(NotificationSettings::default())
    }
    /// 更新通知设置。
    async fn update_notification_settings(
        &self,
        _user_id: u32,
        _settings: &NotificationSettings,
    ) -> Result<NotificationSettings, DBError> {
        Err(DBError::NotFound)
    }
    /// 设置按会话静音。
    async fn set_conversation_mute(
        &self,
        _user_id: u32,
        _peer_id: u32,
        _is_group: bool,
        _muted: bool,
        _muted_until: Option<i64>,
    ) -> Result<ConversationMuteInfo, DBError> {
        Err(DBError::NotFound)
    }
    /// 获取按会话静音设置。
    async fn get_conversation_mute(
        &self,
        _user_id: u32,
        _peer_id: u32,
        _is_group: bool,
    ) -> Result<ConversationMuteInfo, DBError> {
        Ok(ConversationMuteInfo {
            peer_id: _peer_id,
            is_group: _is_group,
            muted: false,
            muted_until: None,
        })
    }
    /// 判断推送是否应被全局 DND/会话静音抑制（@提及可绕过会话静音）。
    async fn is_push_suppressed(
        &self,
        _user_id: u32,
        _peer_id: u32,
        _is_group: bool,
        _is_mention: bool,
        _now: i64,
    ) -> Result<bool, DBError> {
        Ok(false)
    }
}

// 综合 trait，将所有子 trait 组合起来
#[async_trait]
pub trait DB: InitDB + UserDB + FriendDB + GroupDB + MessageDB + ManagerDB + PushDB {}

impl<T> DB for T where T: InitDB + UserDB + FriendDB + GroupDB + MessageDB + ManagerDB + PushDB {}
