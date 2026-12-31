use axum::extract::ws::Message;
use log::{debug, error, warn};
use uchat_model::{
    MessageType, frame::FrameCodec, message::ServerMessage, request::RequestResponse,
};

use super::super::Request;
use super::super::utils::{sanitize_mentions, validate_message_content};
use crate::metrics::METRICS;

impl Request {
    async fn reply_target_valid(
        &self,
        reply_to_message_id: u64,
        is_group: bool,
        sender_id: u32,
        peer_id: u32,
    ) -> Result<bool, crate::db::error::DBError> {
        let meta = self
            .db
            .get_message_meta(reply_to_message_id, is_group)
            .await?;
        let Some(meta) = meta else {
            return Ok(false);
        };
        if is_group {
            Ok(meta.peer_id == peer_id)
        } else {
            Ok((meta.sender_id == sender_id && meta.peer_id == peer_id)
                || (meta.sender_id == peer_id && meta.peer_id == sender_id))
        }
    }

    /// 发送给用户所有的 WebSocket 连接（带 ACK/错误反馈；兼容旧调用，内部仍做一次会话校验）。
    pub async fn send_to_user_v2(
        &self,
        sender_session_id: &str,
        client_id: u64,
        receiver_id: u32,
        msg: &str,
    ) {
        let Some(sender_id) = self.check_session(sender_session_id).await else {
            warn!(
                "未能获取会话 {} 对应的用户ID，放弃处理此条消息",
                crate::utils::session_fingerprint(sender_session_id)
            );
            return;
        };
        self.send_to_user_v2_as(
            sender_session_id,
            sender_id,
            client_id,
            receiver_id,
            msg,
            None,
        )
        .await;
    }

    /// 已认证 WebSocket 连接发送私聊消息（不再逐条查询 Redis session）。
    pub async fn send_to_user_v2_as(
        &self,
        sender_session_id: &str,
        sender_id: u32,
        client_id: u64,
        receiver_id: u32,
        msg: &str,
        reply_to_message_id: Option<u64>,
    ) {
        if let Err(message) = validate_message_content(msg) {
            warn!("用户 {} 私聊消息校验失败: {}", sender_id, message);
            self.send_ws_error(sender_session_id, client_id, 400, message)
                .await;
            return;
        }
        if receiver_id == sender_id {
            warn!("用户 {} 不能给自己发送私聊消息", sender_id);
            self.send_ws_error(sender_session_id, client_id, 400, "不能给自己发送消息")
                .await;
            return;
        }
        match self.db.get_userinfo(receiver_id).await {
            Ok(Some(_)) => {}
            Ok(None) => {
                warn!(
                    "用户 {} 发送私聊消息失败: 接收用户 {} 不存在",
                    sender_id, receiver_id
                );
                self.send_ws_error(sender_session_id, client_id, 404, "接收用户不存在")
                    .await;
                return;
            }
            Err(e) => {
                error!("校验私聊接收用户 {} 失败: {}", receiver_id, e);
                self.send_ws_error(sender_session_id, client_id, 500, "服务器内部错误")
                    .await;
                return;
            }
        }
        if let Some(reply_id) = reply_to_message_id {
            match self
                .reply_target_valid(reply_id, false, sender_id, receiver_id)
                .await
            {
                Ok(true) => {}
                Ok(false) => {
                    self.send_ws_error(sender_session_id, client_id, 400, "回复的消息不存在")
                        .await;
                    return;
                }
                Err(e) => {
                    error!("校验回复目标失败: {}", e);
                    self.send_ws_error(sender_session_id, client_id, 500, "服务器内部错误")
                        .await;
                    return;
                }
            }
        }
        match self
            .db
            .add_message_idempotent_with_meta(
                sender_id,
                receiver_id,
                MessageType::Text,
                msg,
                client_id,
                reply_to_message_id,
                &[],
            )
            .await
        {
            Ok((timestamp, message_id, is_new)) => {
                if is_new {
                    METRICS.message_sent(false);
                }
                debug!(
                    "用户 {} 发送私聊消息给用户 {} 成功，消息message_id: {}, timestamp: {}",
                    sender_id, receiver_id, message_id, timestamp
                );
                if is_new && self.push.is_enabled() {
                    let online = self.sessions.get_ws_online_user_ids(&[receiver_id]).await;
                    if !online.contains(&receiver_id) {
                        self.push.notify_offline(
                            vec![receiver_id],
                            crate::push::PushPayload {
                                user_id: receiver_id,
                                title: "新消息".to_string(),
                                body: msg.chars().take(120).collect(),
                                sender_id,
                                peer_id: sender_id,
                                original_peer_id: receiver_id,
                                is_group: false,
                                message_id,
                                message_type: MessageType::Text,
                                timestamp,
                                tokens: Vec::new(),
                                mentions: Vec::new(),
                            },
                        );
                    }
                }
                self.send_ws_ack(
                    sender_session_id,
                    client_id,
                    message_id,
                    timestamp,
                    receiver_id,
                    false,
                )
                .await;
                let server_message = ServerMessage::SendMessage {
                    message_id,
                    sender: sender_id,
                    receiver: receiver_id,
                    message: msg.to_string(),
                    timestamp,
                    reply_to_message_id,
                };
                let frame = match server_message.to_frame() {
                    Ok(frame) => frame,
                    Err(e) => {
                        error!("编码私聊消息协议帧失败: {:?}", e);
                        return;
                    }
                };
                if is_new {
                    self.event_bus
                        .broadcast_frame(&self.sessions, &[receiver_id, sender_id], frame)
                        .await;
                } else {
                    self.sessions
                        .send_to_session(sender_session_id, Message::Binary(frame.into()))
                        .await;
                }
            }
            Err(e) => {
                error!(
                    "用户 {} 发送私聊消息给用户 {} 失败: {:?}",
                    sender_id, receiver_id, e
                );
                self.send_ws_error(sender_session_id, client_id, 500, "发送失败")
                    .await;
            }
        }
    }

    /// 根据群号发送群消息（广播已编码二进制帧）。
    pub async fn send_to_group(&self, group_id: u32, msg: Message) {
        let member_ids = self.get_group_member_ids(group_id).await;
        let member_ids = match member_ids {
            Ok(ids) => ids,
            Err(e) => {
                error!("在发送群组消息时，获取群组 {} 成员失败: {:?}", group_id, e);
                return;
            }
        };
        let frame = match msg {
            Message::Binary(bytes) => bytes.to_vec(),
            other => {
                warn!("send_to_group 只支持二进制协议帧，忽略消息: {:?}", other);
                return;
            }
        };
        self.event_bus
            .broadcast_frame(&self.sessions, &member_ids, frame)
            .await;
    }

    /// 兼容旧调用（内部做一次会话校验）。
    pub async fn send_to_group_v2(
        &self,
        sender_session_id: &str,
        client_id: u64,
        group_id: u32,
        msg: &str,
    ) {
        let Some(sender_id) = self.check_session(sender_session_id).await else {
            warn!(
                "未能获取会话 {} 对应的用户ID，放弃处理此条消息",
                crate::utils::session_fingerprint(sender_session_id)
            );
            return;
        };
        self.send_to_group_v2_as(
            sender_session_id,
            sender_id,
            client_id,
            group_id,
            msg,
            None,
            &[],
        )
        .await;
    }

    /// 已认证 WebSocket 连接发送群聊消息（支持回复与 @提及）。
    #[allow(clippy::too_many_arguments)]
    pub async fn send_to_group_v2_as(
        &self,
        sender_session_id: &str,
        sender_id: u32,
        client_id: u64,
        group_id: u32,
        msg: &str,
        reply_to_message_id: Option<u64>,
        mentions: &[u32],
    ) {
        if let Err(message) = validate_message_content(msg) {
            warn!("用户 {} 群聊消息校验失败: {}", sender_id, message);
            self.send_ws_error(sender_session_id, client_id, 400, message)
                .await;
            return;
        }
        let member_ids = match self.get_group_member_ids(group_id).await {
            Ok(member_ids) if member_ids.contains(&sender_id) => member_ids,
            Ok(_) => {
                warn!(
                    "用户 {} 不是群组 {} 的成员，拒绝发送消息",
                    sender_id, group_id
                );
                self.send_ws_error(sender_session_id, client_id, 403, "不是群成员")
                    .await;
                return;
            }
            Err(e) => {
                error!("校验群组 {} 成员关系失败: {}", group_id, e);
                self.send_ws_error(sender_session_id, client_id, 500, "服务器内部错误")
                    .await;
                return;
            }
        };
        if let Some(reason) = self.group_send_denied_reason(group_id, sender_id).await {
            self.send_ws_error(sender_session_id, client_id, 403, reason)
                .await;
            return;
        }
        // 仅保留当前群成员，去重并限制数量。
        let mentions = sanitize_mentions(mentions, &member_ids);
        if let Some(reply_id) = reply_to_message_id {
            match self
                .reply_target_valid(reply_id, true, sender_id, group_id)
                .await
            {
                Ok(true) => {}
                Ok(false) => {
                    self.send_ws_error(sender_session_id, client_id, 400, "回复的消息不存在")
                        .await;
                    return;
                }
                Err(e) => {
                    error!("校验回复目标失败: {}", e);
                    self.send_ws_error(sender_session_id, client_id, 500, "服务器内部错误")
                        .await;
                    return;
                }
            }
        }
        match self
            .db
            .add_group_message_idempotent_with_meta(
                group_id,
                sender_id,
                MessageType::Text,
                msg,
                client_id,
                reply_to_message_id,
                &mentions,
            )
            .await
        {
            Ok((timestamp, message_id, is_new)) => {
                if is_new {
                    METRICS.message_sent(true);
                }
                debug!(
                    "用户 {} 发送群消息给 {} 成功，消息message_id: {}, timestamp: {}",
                    sender_id, group_id, message_id, timestamp
                );
                if is_new && self.push.is_enabled() {
                    let online = self.sessions.get_ws_online_user_ids(&member_ids).await;
                    let offline: Vec<u32> = member_ids
                        .iter()
                        .copied()
                        .filter(|id| *id != sender_id && !online.contains(id))
                        .collect();
                    self.push.notify_offline(
                        offline,
                        crate::push::PushPayload {
                            user_id: 0,
                            title: "群组新消息".to_string(),
                            body: msg.chars().take(120).collect(),
                            sender_id,
                            peer_id: group_id,
                            original_peer_id: group_id,
                            is_group: true,
                            message_id,
                            message_type: MessageType::Text,
                            timestamp,
                            tokens: Vec::new(),
                            mentions: mentions.clone(),
                        },
                    );
                }
                self.send_ws_ack(
                    sender_session_id,
                    client_id,
                    message_id,
                    timestamp,
                    group_id,
                    true,
                )
                .await;
                let server_message = ServerMessage::SendGroupMessage {
                    message_id,
                    sender: sender_id,
                    group_id,
                    message: msg.to_string(),
                    timestamp,
                    reply_to_message_id,
                    mentions: mentions.clone(),
                };
                let frame = match server_message.to_frame() {
                    Ok(frame) => frame,
                    Err(e) => {
                        error!("编码群聊消息协议帧失败: {:?}", e);
                        return;
                    }
                };
                if is_new {
                    self.send_to_group(group_id, Message::Binary(frame.into()))
                        .await;
                } else {
                    self.sessions
                        .send_to_session(sender_session_id, Message::Binary(frame.into()))
                        .await;
                }
            }
            Err(e) => {
                error!("用户 {} 发送群消息给 {} 失败: {:?}", sender_id, group_id, e);
                self.send_ws_error(sender_session_id, client_id, 500, "发送失败")
                    .await;
            }
        }
    }
}

#[allow(dead_code)]
fn _assert_response(_: RequestResponse<()>) {}
