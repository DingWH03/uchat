use log::error;
use uchat_model::{
    MessageType, SessionMessage, frame::FrameCodec, message::ServerMessage,
    request::RequestResponse,
};

use super::super::Request;
use super::super::utils::MAX_MEDIA_BYTES;
use crate::metrics::METRICS;

impl Request {
    /// 上传并发送媒体消息：图片/文件/视频/音频统一存储到对象存储并广播 URL。
    pub async fn send_media(
        &self,
        sender_id: u32,
        peer_id: u32,
        is_group: bool,
        file_name: &str,
        bytes: &bytes::Bytes,
    ) -> RequestResponse<SessionMessage> {
        if bytes.is_empty() || bytes.len() > MAX_MEDIA_BYTES {
            METRICS.media_rejected();
            return RequestResponse::bad_request("媒体文件大小超出限制（最大 25 MiB）");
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
            Ok(url) => {
                METRICS.media_uploaded(bytes.len());
                url
            }
            Err(e) => {
                error!("上传媒体文件失败: {}", e);
                return RequestResponse::err("服务器内部错误");
            }
        };

        // 尽力生成缩略图（客户端按 `_thumb.jpg` 约定推导 URL）；生成失败不阻塞消息发送。
        if let Some(thumb) =
            crate::media_thumbnail::generate_media_thumbnail(bytes.clone(), message_type).await
        {
            let thumb_path = crate::media_thumbnail::thumbnail_object_path(&object_path);
            match self.storage.upload(&thumb_path, &thumb, "image/jpeg").await {
                Ok(_) => METRICS.media_thumbnail_generated(),
                Err(e) => log::warn!("上传媒体缩略图失败 {}: {}", thumb_path, e),
            }
        }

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
                        mentions: Vec::new(),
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
                    reply_to_message_id: None,
                    mentions: Vec::new(),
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
                            mentions: Vec::new(),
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
                    reply_to_message_id: None,
                    mentions: Vec::new(),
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
