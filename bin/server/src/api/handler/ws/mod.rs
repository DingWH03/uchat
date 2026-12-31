use crate::metrics::METRICS;
use crate::server::AppState;
use axum::extract::ws::{Message, WebSocket};
use futures::{sink::SinkExt, stream::StreamExt};
use log::{debug, error, info, warn};
use std::time::Duration;
use tokio::sync::mpsc;
use uchat_model::frame::{FrameCodec, FrameError};
use uchat_model::message::{ClientMessage, ServerMessage};

const SESSION_REVALIDATE_INTERVAL: Duration = Duration::from_secs(30);

/// WebSocket 握手已认证后的连接上下文；按固定周期复验 session，而非每条消息都查 Redis。
struct WsAuth {
    user_id: u32,
    session_id: String,
}

impl WsAuth {
    fn new(user_id: u32, session_id: String) -> Self {
        Self {
            user_id,
            session_id,
        }
    }

    async fn revalidate(&mut self, state: &AppState) -> bool {
        match state.request.check_session(&self.session_id).await {
            Some(user_id) => {
                self.user_id = user_id;
                true
            }
            None => false,
        }
    }
}

/// 处理 WebSocket 连接的实际逻辑
pub async fn handle_socket(socket: WebSocket, user_id: u32, session_id: String, state: AppState) {
    METRICS.ws_connected();
    let session_fp = crate::utils::session_fingerprint(&session_id);
    info!("WebSocket 连接已建立，会话指纹: {}", session_fp);

    let (mut ws_sender, mut ws_receiver) = socket.split();
    let (tx, mut rx) = mpsc::unbounded_channel::<Message>();
    let session_fp_for_task = session_fp.clone();

    state
        .request
        .register_session(user_id, &session_id, tx)
        .await;
    info!("会话 {} 已注册到 SessionManager", session_fp);

    tokio::spawn(async move {
        while let Some(msg) = rx.recv().await {
            METRICS.ws_frame_sent();
            if ws_sender.send(msg).await.is_err() {
                break;
            }
        }
        info!(
            "MPSC 到 WebSocket 转发任务结束，会话指纹: {}",
            session_fp_for_task
        );
    });

    debug!("开始监听会话 {} 的后续消息...", session_fp);
    let mut auth = WsAuth::new(user_id, session_id.clone());
    let mut revalidate = tokio::time::interval_at(
        tokio::time::Instant::now() + SESSION_REVALIDATE_INTERVAL,
        SESSION_REVALIDATE_INTERVAL,
    );
    revalidate.set_missed_tick_behavior(tokio::time::MissedTickBehavior::Delay);

    loop {
        tokio::select! {
            msg_result = ws_receiver.next() => {
                let Some(msg_result) = msg_result else { break; };
                match msg_result {
                    Ok(Message::Text(text)) => {
                        METRICS.ws_frame_received();
                        warn!(
                            "会话 {} 收到不支持的文本消息 ({} 字节)，仅支持二进制协议帧；关闭连接",
                            session_fp,
                            text.len()
                        );
                        state
                            .request
                            .send_to_session(&session_id, Message::Close(None))
                            .await;
                        break;
                    }
                    Ok(Message::Binary(bin)) => {
                        METRICS.ws_frame_received();
                        debug!("会话 {} 收到二进制消息 ({} 字节)", session_fp, bin.len());
                        socket_handle_binary(&auth, &bin, state.clone()).await;
                    }
                    Ok(Message::Ping(pong)) => {
                        debug!("会话 {} 收到 Ping 消息", session_fp);
                        state
                            .request
                            .send_to_session(&session_id, Message::Pong(pong))
                            .await;
                    }
                    Ok(Message::Pong(_)) => {
                        debug!("会话 {} 收到 Pong 消息", session_fp);
                    }
                    Ok(Message::Close(close_frame)) => {
                        debug!("会话 {} 收到 Close 消息: {:?}", session_fp, close_frame);
                        break;
                    }
                    Err(e) => {
                        warn!("会话 {} WebSocket 接收错误: {}", session_fp, e);
                        break;
                    }
                }
            }
            _ = revalidate.tick() => {
                if !auth.revalidate(&state).await {
                    warn!("会话 {} 定期复验失败，关闭 WebSocket", session_fp);
                    state
                        .request
                        .send_to_session(&session_id, Message::Close(None))
                        .await;
                    break;
                }
            }
        }
    }

    info!("WebSocket 连接断开。正在清理会话 {}", session_fp);
    state.request.unregister_session(user_id, &session_id).await;
    METRICS.ws_disconnected();
    info!("WebSocket 处理任务结束，会话指纹: {}", session_fp);
}

/// 处理二进制协议帧消息
async fn socket_handle_binary(auth: &WsAuth, data: &[u8], state: AppState) {
    let session_id = auth.session_id.as_str();
    let user_id = auth.user_id;
    match ClientMessage::from_frame(data) {
        Ok(ClientMessage::SendMessage {
            client_id,
            receiver,
            message,
            reply_to_message_id,
        }) => {
            debug!(
                "私聊：发送给 {}, 内容长度: {}, client_id={}",
                receiver,
                message.len(),
                client_id
            );
            state
                .request
                .send_to_user_v2_as(
                    session_id,
                    user_id,
                    client_id,
                    receiver,
                    &message,
                    reply_to_message_id,
                )
                .await;
        }
        Ok(ClientMessage::SendGroupMessage {
            client_id,
            group_id,
            message,
            reply_to_message_id,
            mentions,
        }) => {
            debug!(
                "群聊：群号 {}, 内容长度: {}, client_id={}, mentions={}",
                group_id,
                message.len(),
                client_id,
                mentions.len()
            );
            state
                .request
                .send_to_group_v2_as(
                    session_id,
                    user_id,
                    client_id,
                    group_id,
                    &message,
                    reply_to_message_id,
                    &mentions,
                )
                .await;
        }
        Ok(ClientMessage::EditMessage {
            message_id,
            is_group,
            message,
        }) => {
            state
                .request
                .edit_message_as(user_id, session_id, message_id, is_group, &message)
                .await;
        }
        Ok(ClientMessage::RecallMessage {
            message_id,
            is_group,
        }) => {
            state
                .request
                .recall_message_as(user_id, session_id, message_id, is_group)
                .await;
        }
        Ok(ClientMessage::Typing { peer_id, is_group }) => {
            state
                .request
                .send_typing_as(user_id, peer_id, is_group)
                .await;
        }
        Err(FrameError::InvalidVersion(version)) => {
            METRICS.message_error();
            warn!(
                "会话 {} 协议版本 v{} 过旧（需要 v{}），返回升级提示并关闭连接",
                crate::utils::session_fingerprint(session_id),
                version,
                uchat_model::frame::VERSION
            );
            let hint = ServerMessage::Error {
                client_id: 0,
                code: 426,
                message: format!(
                    "客户端协议版本 v{version} 过旧，请升级客户端（当前需要 v{}）",
                    uchat_model::frame::VERSION
                ),
            };
            if let Ok(frame) = hint.to_frame() {
                state
                    .request
                    .send_to_session(session_id, Message::Binary(frame.into()))
                    .await;
            }
            state
                .request
                .send_to_session(session_id, Message::Close(None))
                .await;
        }
        Err(e) => {
            METRICS.message_error();
            error!(
                "会话 {} 二进制消息协议帧解析失败: {}",
                crate::utils::session_fingerprint(session_id),
                e
            );
        }
    }
}
