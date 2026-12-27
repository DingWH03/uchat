// api/request/messages.rs

use std::collections::HashMap;

use super::Request;
use log::error;
use uchat_model::{IdMessagePair, SessionMessage, request::RequestResponse};

impl Request {
    /// 获取群聊聊天记录（仅群成员可见）
    pub async fn get_group_messages(
        &self,
        user_id: u32,
        group_id: u32,
        offset: u32,
    ) -> RequestResponse<Vec<SessionMessage>> {
        if !self.is_group_member(group_id, user_id).await {
            return RequestResponse::forbidden();
        }
        match self.db.get_group_messages(group_id, offset).await {
            Ok(list) => RequestResponse::ok("获取成功", list),
            Err(e) => {
                error!("获取群聊聊天记录失败，检查数据库错误: {}", e);
                RequestResponse::err("服务器内部错误")
            }
        }
    }
    /// 获取私聊聊天记录
    pub async fn get_messages(
        &self,
        sender: u32,
        receiver: u32,
        offset: u32,
    ) -> RequestResponse<Vec<SessionMessage>> {
        match self.db.get_messages(sender, receiver, offset).await {
            Ok(list) => RequestResponse::ok("获取成功", list),
            Err(e) => {
                error!("获取群聊聊天记录失败，检查数据库错误: {}", e);
                RequestResponse::err("服务器内部错误")
            }
        }
    }
    /// 获取某群聊最新一条消息时间戳（仅群成员可见）
    pub async fn get_latest_timestamp_of_group(
        &self,
        user_id: u32,
        group_id: u32,
    ) -> RequestResponse<Option<i64>> {
        if !self.is_group_member(group_id, user_id).await {
            return RequestResponse::forbidden();
        }
        match self.db.get_latest_timestamp_of_group(group_id).await {
            Ok(timestamp) => RequestResponse::ok("获取成功", timestamp),
            Err(e) => {
                error!("获取群聊最新消息时间戳失败，检查数据库错误: {}", e);
                RequestResponse::err("服务器内部错误")
            }
        }
    }
    /// 获取用户所有群聊最新一条消息时间戳
    pub async fn get_latest_timestamps_of_all_groups(
        &self,
        user_id: u32,
    ) -> RequestResponse<HashMap<u32, i64>> {
        match self.db.get_latest_timestamps_of_all_groups(user_id).await {
            Ok(timestamps) => RequestResponse::ok("获取成功", timestamps),
            Err(e) => {
                error!("获取用户所有群聊最新消息时间戳失败，检查数据库错误: {}", e);
                RequestResponse::err("服务器内部错误")
            }
        }
    }
    /// 当前用户所有群聊中最新的一条消息的时间戳（全局最大）
    pub async fn get_latest_timestamp_of_all_group_messages(
        &self,
        group_id: u32,
    ) -> RequestResponse<Option<i64>> {
        match self
            .db
            .get_latest_timestamp_of_all_group_messages(group_id)
            .await
        {
            Ok(timestamp) => RequestResponse::ok("获取成功", timestamp),
            Err(e) => {
                error!(
                    "获取当前用户所有群聊最新消息时间戳失败，检查数据库错误: {}",
                    e
                );
                RequestResponse::err("服务器内部错误")
            }
        }
    }
    /// 某个群某时间之后的消息（仅群成员可见）
    pub async fn get_group_messages_after_timestamp(
        &self,
        user_id: u32,
        group_id: u32,
        after: i64,
        after_id: Option<u64>,
        limit: u32,
    ) -> RequestResponse<Vec<SessionMessage>> {
        if !self.is_group_member(group_id, user_id).await {
            return RequestResponse::forbidden();
        }
        match self
            .db
            .get_group_messages_after_timestamp(
                group_id,
                after,
                after_id,
                uchat_model::request::clamp_after_limit(limit),
            )
            .await
        {
            Ok(messages) => RequestResponse::ok("获取成功", messages),
            Err(e) => {
                error!("获取群聊某时间之后的消息失败，检查数据库错误: {}", e);
                RequestResponse::err("服务器内部错误")
            }
        }
    }
    /// 当前用户所有群某时间之后的消息
    pub async fn get_all_group_messages_after_timestamp(
        &self,
        user_id: u32,
        after: i64,
        after_id: Option<u64>,
        limit: u32,
    ) -> RequestResponse<Vec<IdMessagePair>> {
        match self
            .db
            .get_all_group_messages_after_timestamp(
                user_id,
                after,
                after_id,
                uchat_model::request::clamp_after_limit(limit),
            )
            .await
        {
            Ok(messages) => RequestResponse::ok("获取成功", messages),
            Err(e) => {
                error!(
                    "获取当前用户所有群某时间之后的消息失败，检查数据库错误: {}",
                    e
                );
                RequestResponse::err("服务器内部错误")
            }
        }
    }
    /// 获取与某个用户的最后一条私聊消息时间戳
    pub async fn get_latest_timestamp_with_user(
        &self,
        my_id: u32,
        friend_id: u32,
    ) -> RequestResponse<Option<i64>> {
        match self
            .db
            .get_latest_timestamp_with_user(my_id, friend_id)
            .await
        {
            Ok(timestamp) => RequestResponse::ok("获取成功", timestamp),
            Err(e) => {
                error!(
                    "获取与用户 {} 的最后一条私聊消息时间戳失败，检查数据库错误: {}",
                    friend_id, e
                );
                RequestResponse::err("服务器内部错误")
            }
        }
    }
    /// 获取当前用户所有私聊会话的最后时间戳（按对方用户 ID 映射）
    pub async fn get_latest_timestamps_of_all_private_chats(
        &self,
        user_id: u32,
    ) -> RequestResponse<HashMap<u32, i64>> {
        match self
            .db
            .get_latest_timestamps_of_all_private_chats(user_id)
            .await
        {
            Ok(timestamps) => RequestResponse::ok("获取成功", timestamps),
            Err(e) => {
                error!(
                    "获取当前用户所有私聊会话的最后时间戳失败，检查数据库错误: {}",
                    e
                );
                RequestResponse::err("服务器内部错误")
            }
        }
    }
    /// 获取当前用户所有私聊中最新的一条消息时间戳（全局最大）
    pub async fn get_latest_timestamp_of_all_private_messages(
        &self,
        user_id: u32,
    ) -> RequestResponse<Option<i64>> {
        match self
            .db
            .get_latest_timestamp_of_all_private_messages(user_id)
            .await
        {
            Ok(timestamp) => RequestResponse::ok("获取成功", timestamp),
            Err(e) => {
                error!(
                    "获取当前用户所有私聊中最新消息时间戳失败，检查数据库错误: {}",
                    e
                );
                RequestResponse::err("服务器内部错误")
            }
        }
    }
    /// 获取与某个用户某时间之后的聊天记录（时间递增）
    pub async fn get_private_messages_after_timestamp(
        &self,
        my_id: u32,
        friend_id: u32,
        after: i64,
        after_id: Option<u64>,
        limit: u32,
    ) -> RequestResponse<Vec<SessionMessage>> {
        match self
            .db
            .get_private_messages_after_timestamp(
                my_id,
                friend_id,
                after,
                after_id,
                uchat_model::request::clamp_after_limit(limit),
            )
            .await
        {
            Ok(messages) => RequestResponse::ok("获取成功", messages),
            Err(e) => {
                error!(
                    "获取与用户 {} 的某时间之后的聊天记录失败，检查数据库错误: {}",
                    friend_id, e
                );
                RequestResponse::err("服务器内部错误")
            }
        }
    }
    /// 获取所有私聊消息中某时间之后的所有聊天记录（带对方 ID）
    pub async fn get_all_private_messages_after_timestamp(
        &self,
        user_id: u32,
        after: i64,
        after_id: Option<u64>,
        limit: u32,
    ) -> RequestResponse<Vec<IdMessagePair>> {
        match self
            .db
            .get_all_private_messages_after_timestamp(
                user_id,
                after,
                after_id,
                uchat_model::request::clamp_after_limit(limit),
            )
            .await
        {
            Ok(messages) => RequestResponse::ok("获取成功", messages),
            Err(e) => {
                error!(
                    "获取当前用户所有私聊消息中某时间之后的聊天记录失败，检查数据库错误: {}",
                    e
                );
                RequestResponse::err("服务器内部错误")
            }
        }
    }

    /// 标记会话已读位置（服务端单调保存，用于多设备未读/已读同步）。
    pub async fn mark_conversation_read(
        &self,
        user_id: u32,
        peer_id: u32,
        is_group: bool,
        message_id: u64,
        timestamp: i64,
    ) -> RequestResponse<()> {
        if is_group && !self.is_group_member(peer_id, user_id).await {
            return RequestResponse::forbidden();
        }
        match self
            .db
            .mark_conversation_read(user_id, peer_id, is_group, message_id, timestamp)
            .await
        {
            Ok(()) => RequestResponse::ok("已标记已读", ()),
            Err(e) => {
                error!("保存已读游标失败: {}", e);
                RequestResponse::err("服务器内部错误")
            }
        }
    }

    pub async fn get_conversation_read(
        &self,
        user_id: u32,
        peer_id: u32,
        is_group: bool,
    ) -> RequestResponse<Option<uchat_model::ConversationReadCursor>> {
        if is_group && !self.is_group_member(peer_id, user_id).await {
            return RequestResponse::forbidden();
        }
        match self
            .db
            .get_conversation_read(user_id, peer_id, is_group)
            .await
        {
            Ok(cursor) => RequestResponse::ok("获取成功", cursor),
            Err(e) => {
                error!("查询已读游标失败: {}", e);
                RequestResponse::err("服务器内部错误")
            }
        }
    }
}
