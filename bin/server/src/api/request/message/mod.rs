//! 消息相关业务逻辑，按发送、编辑/撤回、已读/历史、媒体、变更同步拆分。
mod changes;
mod edit;
mod interactions;
mod media;
mod read;
mod send;

use axum::extract::ws::Message;
use uchat_model::frame::FrameCodec;
use uchat_model::message::ServerMessage;

use super::Request;

impl Request {
    /// 根据 session_id 直接发送消息帧（仅本机连接）。
    pub async fn send_to_session(&self, session_id: &str, msg: Message) {
        self.sessions.send_to_session(session_id, msg).await
    }

    pub(super) async fn send_ws_error(
        &self,
        session_id: &str,
        client_id: u64,
        code: u16,
        message: &str,
    ) {
        crate::metrics::METRICS.message_error();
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

    pub(super) async fn send_ws_ack(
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
}
