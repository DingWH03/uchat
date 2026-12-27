use axum::extract::ws::Message;
use log::{debug, error, warn};
use uchat_model::{
    MessageType, SessionMessage,
    frame::FrameCodec,
    message::{RECALLED_MESSAGE_TEXT, ServerMessage},
    request::RequestResponse,
};

use super::Request;
use super::utils::validate_message_content;

impl Request {
    /// 根据session_id发送消息
    pub async fn send_to_session(&self, session_id: &str, msg: Message) {
        self.sessions.send_to_session(session_id, msg).await
    }

    async fn send_ws_error(&self, session_id: &str, client_id: u64, code: u16, message: &str) {
        let server_message = ServerMessage::Error {
            client_id,
            code,
            message: message.to_string(),
        };
        if let Ok(frame) = server_message.to_frame() {
            self.sessions
                .send_to_session(session_id, Message::Binary(frame.into()))
                .await;
        }
    }

    async fn send_ws_ack(
        &self,
        session_id: &str,
        client_id: u64,
        message_id: u64,
        timestamp: i64,
        peer_id: u32,
        is_group: bool,
    ) {
        let server_message = ServerMessage::Ack {
            client_id,
            message_id,
            timestamp,
            peer_id,
            is_group,
        };
        if let Ok(frame) = server_message.to_frame() {
            self.sessions
                .send_to_session(session_id, Message::Binary(frame.into()))
                .await;
        }
    }

    /// 发送给用户所有的 WebSocket 连接（v2 版，支持二进制帧与 ACK）。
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
        match self
            .db
            .add_message_idempotent(sender_id, receiver_id, MessageType::Text, msg, client_id)
            .await
        {
            Ok((timestamp, message_id, is_new)) => {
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

    /// 根据群号发送群消息
    /// 如果群组不存在或发送失败，返回 false
    /// 先读取群聊成员列表，然后发送消息给每个成员
    pub async fn send_to_group(&self, group_id: u32, msg: Message) {
        // 1. 先查cache
        let member_ids = self.get_group_member_ids(group_id).await;
        let member_ids = match member_ids {
            Ok(ids) => ids,
            Err(e) => {
                error!("在发送群组消息时，获取群组 {} 成员失败: {:?}", group_id, e);
                return;
            }
        };

        let recipients: Vec<u32> = member_ids.into_iter().collect();
        let frame = match msg {
            Message::Binary(bytes) => bytes.to_vec(),
            other => {
                warn!("send_to_group 只支持二进制协议帧，忽略消息: {:?}", other);
                return;
            }
        };
        self.event_bus
            .broadcast_frame(&self.sessions, &recipients, frame)
            .await;
    }

    /// 根据群号发送群消息（带 ACK/错误反馈）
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
        match self
            .db
            .add_group_message_idempotent(group_id, sender_id, MessageType::Text, msg, client_id)
            .await
        {
            Ok((timestamp, message_id, is_new)) => {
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

    /// 编辑消息（仅文本消息、仅发送者本人）。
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

    /// 撤回消息（仅发送者本人；以占位文案覆盖并广播更新）。
    pub async fn recall_message(&self, session_id: &str, message_id: u64, is_group: bool) {
        let Some(user_id) = self.check_session(session_id).await else {
            self.send_ws_error(session_id, 0, 401, "未登录").await;
            return;
        };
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

    /// 转发输入状态（临时事件，不落库）。
    pub async fn send_typing(&self, session_id: &str, peer_id: u32, is_group: bool) {
        let Some(user_id) = self.check_session(session_id).await else {
            return;
        };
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

    /// 拉取当前用户可见的消息编辑/撤回变更（离线补偿）。
    pub async fn get_message_changes(
        &self,
        user_id: u32,
        since: i64,
        after_id: u64,
        after_group: bool,
        limit: u32,
    ) -> RequestResponse<Vec<uchat_model::MessageChange>> {
        match self
            .db
            .get_message_changes(
                user_id,
                since,
                after_id,
                after_group,
                uchat_model::request::clamp_after_limit(limit),
            )
            .await
        {
            Ok(changes) => RequestResponse::ok("获取成功", changes),
            Err(e) => {
                error!("获取消息变更失败: {}", e);
                RequestResponse::err("服务器内部错误")
            }
        }
    }

    /// 上传并发送媒体消息：图片/文件/视频/音频统一存储到对象存储并广播 URL。
    pub async fn send_media(
        &self,
        sender_id: u32,
        peer_id: u32,
        is_group: bool,
        file_name: &str,
        bytes: &[u8],
    ) -> RequestResponse<SessionMessage> {
        const MAX_MEDIA_BYTES: usize = 20 * 1024 * 1024;
        if bytes.is_empty() || bytes.len() > MAX_MEDIA_BYTES {
            return RequestResponse::bad_request("媒体文件大小超出限制（最大 20 MiB）");
        }
        let member_ids = if is_group {
            match self.get_group_member_ids(peer_id).await {
                Ok(ids) if ids.contains(&sender_id) => ids,
                Ok(_) => return RequestResponse::forbidden(),
                Err(e) => {
                    error!("校验群成员失败: {}", e);
                    return RequestResponse::err("服务器内部错误");
                }
            }
        } else {
            Vec::new()
        };
        if !is_group {
            if peer_id == sender_id {
                return RequestResponse::bad_request("不能给自己发送消息");
            }
            match self.db.get_userinfo(peer_id).await {
                Ok(Some(_)) => {}
                Ok(None) => return RequestResponse::bad_request("接收用户不存在"),
                Err(e) => {
                    error!("校验接收用户失败: {}", e);
                    return RequestResponse::err("服务器内部错误");
                }
            }
        }

        let (message_type, ext, content_type) =
            infer_media_type(request_file_name(file_name), bytes);
        let object_path = format!("media/{}/{}.{}", sender_id, uuid::Uuid::new_v4(), ext);
        let url = match self.storage.upload(&object_path, bytes, content_type).await {
            Ok(url) => url,
            Err(e) => {
                error!("上传媒体文件失败: {}", e);
                return RequestResponse::err("服务器内部错误");
            }
        };

        if is_group {
            let (timestamp, message_id) = match self
                .db
                .add_group_message(peer_id, sender_id, message_type, &url)
                .await
            {
                Ok(v) => v,
                Err(e) => {
                    error!("保存群媒体消息失败: {}", e);
                    return RequestResponse::err("服务器内部错误");
                }
            };
            if self.push.is_enabled() {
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
                        body: media_preview(message_type),
                        sender_id,
                        peer_id,
                        original_peer_id: peer_id,
                        is_group: true,
                        message_id,
                        message_type,
                        timestamp,
                        tokens: Vec::new(),
                    },
                );
            }
            let server_message = ServerMessage::GroupMediaMessage {
                message_id,
                sender: sender_id,
                group_id: peer_id,
                message_type,
                message: url.clone(),
                timestamp,
            };
            let frame = match server_message.to_frame() {
                Ok(frame) => frame,
                Err(e) => {
                    error!("编码群媒体消息失败: {:?}", e);
                    return RequestResponse::err("服务器内部错误");
                }
            };
            let recipients = match self.get_group_member_ids(peer_id).await {
                Ok(ids) => ids,
                Err(e) => {
                    error!("获取群成员失败: {}", e);
                    return RequestResponse::err("服务器内部错误");
                }
            };
            self.event_bus
                .broadcast_frame(&self.sessions, &recipients, frame)
                .await;
            RequestResponse::ok(
                "发送成功",
                SessionMessage {
                    message_id,
                    message_type,
                    sender_id,
                    message: url,
                    timestamp,
                },
            )
        } else {
            let (timestamp, message_id) = match self
                .db
                .add_message(sender_id, peer_id, message_type, &url)
                .await
            {
                Ok(v) => v,
                Err(e) => {
                    error!("保存私聊媒体消息失败: {}", e);
                    return RequestResponse::err("服务器内部错误");
                }
            };
            if self.push.is_enabled() {
                let online = self.sessions.get_ws_online_user_ids(&[peer_id]).await;
                if !online.contains(&peer_id) {
                    self.push.notify_offline(
                        vec![peer_id],
                        crate::push::PushPayload {
                            user_id: peer_id,
                            title: "新消息".to_string(),
                            body: media_preview(message_type),
                            sender_id,
                            peer_id: sender_id,
                            original_peer_id: peer_id,
                            is_group: false,
                            message_id,
                            message_type,
                            timestamp,
                            tokens: Vec::new(),
                        },
                    );
                }
            }
            let server_message = ServerMessage::MediaMessage {
                message_id,
                sender: sender_id,
                receiver: peer_id,
                message_type,
                message: url.clone(),
                timestamp,
            };
            let frame = match server_message.to_frame() {
                Ok(frame) => frame,
                Err(e) => {
                    error!("编码私聊媒体消息失败: {:?}", e);
                    return RequestResponse::err("服务器内部错误");
                }
            };
            self.event_bus
                .broadcast_frame(&self.sessions, &[peer_id, sender_id], frame)
                .await;
            RequestResponse::ok(
                "发送成功",
                SessionMessage {
                    message_id,
                    message_type,
                    sender_id,
                    message: url,
                    timestamp,
                },
            )
        }
    }
}

fn request_file_name(file_name: &str) -> &str {
    file_name
}

fn infer_media_type(file_name: &str, bytes: &[u8]) -> (MessageType, String, &'static str) {
    if bytes.starts_with(&[0x89, b'P', b'N', b'G', 0x0d, 0x0a, 0x1a, 0x0a]) {
        return (MessageType::Image, "png".to_string(), "image/png");
    }
    if bytes.starts_with(&[0xff, 0xd8, 0xff]) {
        return (MessageType::Image, "jpg".to_string(), "image/jpeg");
    }
    if bytes.len() >= 12 && &bytes[0..4] == b"RIFF" && &bytes[8..12] == b"WEBP" {
        return (MessageType::Image, "webp".to_string(), "image/webp");
    }
    if bytes.starts_with(b"GIF87a") || bytes.starts_with(b"GIF89a") {
        return (MessageType::Image, "gif".to_string(), "image/gif");
    }
    let ext = file_name
        .rsplit('.')
        .next()
        .filter(|e| !e.is_empty() && e.len() <= 8 && e.chars().all(|c| c.is_ascii_alphanumeric()))
        .map(|e| e.to_ascii_lowercase())
        .unwrap_or_else(|| "bin".to_string());
    let (message_type, mime) = match ext.as_str() {
        "mp4" => (MessageType::Video, "video/mp4"),
        "webm" => (MessageType::Video, "video/webm"),
        "mov" => (MessageType::Video, "video/quicktime"),
        "mkv" => (MessageType::Video, "video/x-matroska"),
        "mp3" => (MessageType::Audio, "audio/mpeg"),
        "wav" => (MessageType::Audio, "audio/wav"),
        "ogg" => (MessageType::Audio, "audio/ogg"),
        "m4a" => (MessageType::Audio, "audio/mp4"),
        "flac" => (MessageType::Audio, "audio/flac"),
        "png" => (MessageType::Image, "image/png"),
        "jpg" | "jpeg" => (MessageType::Image, "image/jpeg"),
        "webp" => (MessageType::Image, "image/webp"),
        "gif" => (MessageType::Image, "image/gif"),
        "pdf" => (MessageType::File, "application/pdf"),
        "txt" => (MessageType::File, "text/plain"),
        _ => (MessageType::File, "application/octet-stream"),
    };
    (message_type, ext, mime)
}

fn media_preview(message_type: MessageType) -> String {
    match message_type {
        MessageType::Image => "[图片]".to_string(),
        MessageType::Video => "[视频]".to_string(),
        MessageType::Audio => "[语音]".to_string(),
        MessageType::File => "[文件]".to_string(),
        MessageType::Text => "[消息]".to_string(),
    }
}
