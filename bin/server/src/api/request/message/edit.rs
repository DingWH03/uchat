use log::error;
use uchat_model::{
    MessageType,
    frame::FrameCodec,
    message::{RECALLED_MESSAGE_TEXT, ServerMessage},
};

use super::super::Request;
use super::super::utils::validate_message_content;

impl Request {
    /// 兼容旧调用（内部做一次 session 校验）。
    pub async fn edit_message(
        &self,
        session_id: &str,
        message_id: u64,
        is_group: bool,
        new_message: &str,
    ) {
        let Some(user_id) = self.check_session(session_id).await else {
            self.send_ws_error(session_id, 0, 401, "未登录").await;
            return;
        };
        self.edit_message_as(user_id, session_id, message_id, is_group, new_message)
            .await;
    }

    /// 已认证连接编辑消息（仅文本消息、仅发送者本人）。
    pub async fn edit_message_as(
        &self,
        user_id: u32,
        session_id: &str,
        message_id: u64,
        is_group: bool,
        new_message: &str,
    ) {
        if let Err(message) = validate_message_content(new_message) {
            self.send_ws_error(session_id, 0, 400, message).await;
            return;
        }
        let meta = match self.db.get_message_meta(message_id, is_group).await {
            Ok(Some(meta)) => meta,
            Ok(None) => {
                self.send_ws_error(session_id, 0, 404, "消息不存在").await;
                return;
            }
            Err(e) => {
                error!("读取消息元信息失败: {}", e);
                self.send_ws_error(session_id, 0, 500, "服务器内部错误")
                    .await;
                return;
            }
        };
        if meta.sender_id != user_id {
            self.send_ws_error(session_id, 0, 403, "只能编辑自己的消息")
                .await;
            return;
        }
        if meta.message_type != MessageType::Text {
            self.send_ws_error(session_id, 0, 400, "仅支持编辑文本消息")
                .await;
            return;
        }
        if let Err(e) = self
            .db
            .update_message_content(message_id, is_group, new_message, false)
            .await
        {
            error!("更新消息内容失败: {}", e);
            self.send_ws_error(session_id, 0, 500, "服务器内部错误")
                .await;
            return;
        }
        self.broadcast_message_updated(
            &meta,
            is_group,
            message_id,
            user_id,
            new_message.to_string(),
        )
        .await;
    }

    /// 兼容旧调用（内部做一次 session 校验）。
    pub async fn recall_message(&self, session_id: &str, message_id: u64, is_group: bool) {
        let Some(user_id) = self.check_session(session_id).await else {
            self.send_ws_error(session_id, 0, 401, "未登录").await;
            return;
        };
        self.recall_message_as(user_id, session_id, message_id, is_group)
            .await;
    }

    /// 已认证连接撤回消息（仅发送者本人；以占位文案覆盖并广播更新）。
    pub async fn recall_message_as(
        &self,
        user_id: u32,
        session_id: &str,
        message_id: u64,
        is_group: bool,
    ) {
        let meta = match self.db.get_message_meta(message_id, is_group).await {
            Ok(Some(meta)) => meta,
            Ok(None) => {
                self.send_ws_error(session_id, 0, 404, "消息不存在").await;
                return;
            }
            Err(e) => {
                error!("读取消息元信息失败: {}", e);
                self.send_ws_error(session_id, 0, 500, "服务器内部错误")
                    .await;
                return;
            }
        };
        if meta.sender_id != user_id {
            self.send_ws_error(session_id, 0, 403, "只能撤回自己的消息")
                .await;
            return;
        }
        if let Err(e) = self
            .db
            .update_message_content(message_id, is_group, RECALLED_MESSAGE_TEXT, true)
            .await
        {
            error!("撤回消息失败: {}", e);
            self.send_ws_error(session_id, 0, 500, "服务器内部错误")
                .await;
            return;
        }
        self.broadcast_message_updated(
            &meta,
            is_group,
            message_id,
            user_id,
            RECALLED_MESSAGE_TEXT.to_string(),
        )
        .await;
    }

    async fn broadcast_message_updated(
        &self,
        meta: &uchat_model::MessageMeta,
        is_group: bool,
        message_id: u64,
        sender_id: u32,
        message: String,
    ) {
        let updated = ServerMessage::MessageUpdated {
            message_id,
            sender: sender_id,
            peer_id: meta.peer_id,
            is_group,
            message,
            timestamp: meta.timestamp,
        };
        let frame = match updated.to_frame() {
            Ok(frame) => frame,
            Err(e) => {
                error!("编码消息更新帧失败: {:?}", e);
                return;
            }
        };
        let recipients = if is_group {
            match self.get_group_member_ids(meta.peer_id).await {
                Ok(ids) => ids,
                Err(e) => {
                    error!("获取群成员失败: {}", e);
                    return;
                }
            }
        } else {
            vec![meta.peer_id, meta.sender_id]
        };
        self.event_bus
            .broadcast_frame(&self.sessions, &recipients, frame)
            .await;
    }

    /// 兼容旧调用（内部做一次 session 校验）。
    pub async fn send_typing(&self, session_id: &str, peer_id: u32, is_group: bool) {
        let Some(user_id) = self.check_session(session_id).await else {
            return;
        };
        self.send_typing_as(user_id, peer_id, is_group).await;
    }

    /// 已认证连接转发输入状态（临时事件，不落库）。
    pub async fn send_typing_as(&self, user_id: u32, peer_id: u32, is_group: bool) {
        if is_group {
            match self.get_group_member_ids(peer_id).await {
                Ok(ids) if ids.contains(&user_id) => {}
                _ => return,
            }
        } else if peer_id == user_id {
            return;
        }
        let frame = match (ServerMessage::Typing {
            user_id,
            peer_id,
            is_group,
        })
        .to_frame()
        {
            Ok(f) => f,
            Err(e) => {
                error!("编码输入状态帧失败: {:?}", e);
                return;
            }
        };
        let recipients = if is_group {
            match self.get_group_member_ids(peer_id).await {
                Ok(ids) => ids.into_iter().filter(|id| *id != user_id).collect(),
                Err(_) => return,
            }
        } else {
            vec![peer_id]
        };
        self.event_bus
            .broadcast_frame(&self.sessions, &recipients, frame)
            .await;
    }
}
