use axum::extract::ws::Message;
use log::{debug, error, warn};
use uchat_model::{frame::FrameCodec, message::ServerMessage, request::RequestResponse, MessageType, SessionMessage};

use super::utils::validate_message_content;
use super::Request;


impl Request {
    /// 根据session_id发送消息
    pub async fn send_to_session(&self, session_id: &str, msg: Message) {
        self.sessions.send_to_session(session_id, msg).await
    }

    /// 发送给用户的所有 WebSocket 连接
    pub async fn send_to_user(&self, user_id: u32, msg: Message) {
        self.sessions.send_to_user(user_id, msg).await
    }

    /// 发送给用户所有的 WebSocket 连接（v2版）
    /// 发送给用户所有的 WebSocket 连接（v2版，支持二进制消息以提升效率）
    pub async fn send_to_user_v2(&self, sender_session_id: &str, receiver_id: u32, msg: &str) {
        let Some(sender_id) = self.check_session(sender_session_id).await else {
            warn!(
                "未能获取会话 {} 对应的用户ID，放弃处理此条消息",
                sender_session_id
            );
            return;
        };
        if let Err(message) = validate_message_content(msg) {
            warn!("用户 {} 私聊消息校验失败: {}", sender_id, message);
            return;
        }
        if receiver_id == sender_id {
            warn!("用户 {} 不能给自己发送私聊消息", sender_id);
            return;
        }
        match self.db.get_userinfo(receiver_id).await {
            Ok(Some(_)) => {}
            Ok(None) => {
                warn!(
                    "用户 {} 发送私聊消息失败: 接收用户 {} 不存在",
                    sender_id, receiver_id
                );
                return;
            }
            Err(e) => {
                error!("校验私聊接收用户 {} 失败: {}", receiver_id, e);
                return;
            }
        }
        // 存储到数据库中
        match self
            .db
            .add_message(sender_id, receiver_id, MessageType::Text, msg)
            .await
        {
            // 新增了消息类型枚举，先在这挖一个坑
            Ok((timestamp, message_id)) => {
                debug!(
                    "用户 {} 发送私聊消息给用户 {} 成功，消息message_id: {}, timestamp: {}",
                    sender_id, receiver_id, message_id, timestamp
                );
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
                // 投递给接收者与发送者的所有在线会话（含跨实例广播）
                self.event_bus
                    .broadcast_frame(&self.sessions, &[receiver_id, sender_id], frame)
                    .await;
            }
            Err(e) => {
                error!(
                    "用户 {} 发送私聊消息给用户 {} 失败: {:?}",
                    sender_id, receiver_id, e
                ); // 如果数据库操作失败，直接返回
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

    /// 根据群号发送群消息
    /// 如果群组不存在或发送失败，返回 false
    /// 先读取群聊成员列表，然后发送消息给每个成员
    pub async fn send_to_group_v2(&self, sender_session_id: &str, group_id: u32, msg: &str) {
        let Some(sender_id) = self.check_session(sender_session_id).await else {
            warn!(
                "未能获取会话 {} 对应的用户ID，放弃处理此条消息",
                sender_session_id
            );
            return;
        };
        if let Err(message) = validate_message_content(msg) {
            warn!("用户 {} 群聊消息校验失败: {}", sender_id, message);
            return;
        }
        match self.get_group_member_ids(group_id).await {
            Ok(member_ids) if member_ids.contains(&sender_id) => {}
            Ok(_) => {
                warn!("用户 {} 不是群组 {} 的成员，拒绝发送消息", sender_id, group_id);
                return;
            }
            Err(e) => {
                error!("校验群组 {} 成员关系失败: {}", group_id, e);
                return;
            }
        }
        // 存储到数据库中
        match self.db.add_group_message(group_id, sender_id, MessageType::Text, msg).await {
            Ok((timestamp, message_id)) => {
                debug!(
                    "用户 {} 发送群消息给 {} 成功，消息message_id: {}, timestamp: {}",
                    sender_id, group_id, message_id, timestamp
                );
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
                self.send_to_group(group_id, Message::Binary(frame.into())).await;
            }
            Err(e) => {
                error!("用户 {} 发送群消息给 {} 失败: {:?}", sender_id, group_id, e); // 如果数据库操作失败，直接返回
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
        if is_group {
            match self.get_group_member_ids(peer_id).await {
                Ok(ids) if ids.contains(&sender_id) => {}
                Ok(_) => return RequestResponse::forbidden(),
                Err(e) => {
                    error!("校验群成员失败: {}", e);
                    return RequestResponse::err("服务器内部错误");
                }
            }
        } else {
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
        let object_path = format!(
            "media/{}/{}.{}",
            sender_id,
            uuid::Uuid::new_v4(),
            ext
        );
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
