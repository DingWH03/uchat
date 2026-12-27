use crate::server::AppState;
use axum::extract::ws::{Message, WebSocket};
use futures::{sink::SinkExt, stream::StreamExt};
use log::{debug, error, info, warn};
use tokio::sync::mpsc; // tokio::sync::Mutex for Request
use uchat_model::frame::FrameCodec;
use uchat_model::message::ClientMessage;
/// 处理 WebSocket 连接的实际逻辑
pub async fn handle_socket(socket: WebSocket, user_id: u32, session_id: String, state: AppState) {
    let session_fp = crate::utils::session_fingerprint(&session_id);
    info!("WebSocket 连接已建立，会话指纹: {}", session_fp);

    // 分割 WebSocket 连接为发送端和接收端
    let (mut ws_sender, mut ws_receiver) = socket.split();

    // 创建一个 MPSC 通道，用于从其他任务向此 WebSocket 连接发送消息
    let (tx, mut rx) = mpsc::unbounded_channel::<Message>();

    // 克隆会话指纹以便在 tokio::spawn 任务中使用
    let session_fp_for_task = session_fp.clone();

    // 注册发送端到 SessionManager
    let req_lock = state.request.clone(); // 获取 Request 的 Mutex 锁 (tokio::sync::Mutex)
    req_lock.register_session(user_id, &session_id, tx).await;
    info!("会话 {} 已注册到 SessionManager", session_fp);
    drop(req_lock); // 及时释放 Mutex 锁

    // 通知客户端连接成功
    // if let Err(e) = ws_sender
    //     .send(Message::Text(axum::extract::ws::Utf8Bytes::from(format!(
    //         "连接成功，会话ID: {}",
    //         session_id
    //     ))))
    //     .await
    // {
    //     warn!("无法发送连接成功消息到会话ID {}: {}", session_id, e);
    //     // 连接可能已经断开，直接返回
    //     return;
    // }

    debug!("开始监听会话 {} 的后续消息...", session_fp);

    // 启动一个独立的 Tokio 任务，用于从 MPSC 接收器接收消息，并将其发送到 WebSocket
    // let ws_sender_clone = ws_sender.clone();
    tokio::spawn(async move {
        while let Some(msg) = rx.recv().await {
            if ws_sender.send(msg).await.is_err() {
                // 如果发送失败，说明 WebSocket 连接已断开
                break;
            }
        }
        info!(
            "MPSC 到 WebSocket 转发任务结束，会话指纹: {}",
            session_fp_for_task
        );
    });

    // 循环处理后续的 WebSocket 消息
    while let Some(msg_result) = ws_receiver.next().await {
        match msg_result {
            Ok(Message::Text(text)) => {
                warn!(
                    "会话 {} 收到不支持的文本消息 ({} 字节)，仅支持二进制协议帧；关闭连接",
                    session_fp,
                    text.len()
                );
                let req_lock = state.request.clone();
                req_lock
                    .send_to_session(&session_id, Message::Close(None))
                    .await;
                break;
            }
            Ok(Message::Binary(bin)) => {
                debug!("会话 {} 收到二进制消息 ({} 字节)", session_fp, bin.len());
                socket_handle_binary(&session_id, &bin, state.clone()).await;
            }
            Ok(Message::Ping(pong)) => {
                debug!("会话 {} 收到 Ping 消息", session_fp);
                let request_lock = state.request.clone(); // 获取 Request 的 Mutex 锁
                request_lock
                    .send_to_session(&session_id, Message::Pong(pong))
                    .await;
            }
            Ok(Message::Pong(_)) => {
                debug!("会话 {} 收到 Pong 消息", session_fp);
            }
            Ok(Message::Close(close_frame)) => {
                debug!("会话 {} 收到 Close 消息: {:?}", session_fp, close_frame);
                break; // 客户端请求关闭连接
            }
            Err(e) => {
                warn!("会话 {} WebSocket 接收错误: {}", session_fp, e);
                break; // 接收错误，退出循环
            }
        }
    }

    // 连接断开后清理 SessionManager
    info!("WebSocket 连接断开。正在清理会话 {}", session_fp);
    let req_lock = state.request.clone(); // 获取 Request 的 Mutex 锁
    req_lock.unregister_session(user_id, &session_id).await;
    drop(req_lock);
    info!("WebSocket 处理任务结束，会话指纹: {}", session_fp);
}

/// 处理二进制协议帧消息
async fn socket_handle_binary(session_id: &str, data: &[u8], state: AppState) {
    match ClientMessage::from_frame(data) {
        Ok(ClientMessage::SendMessage {
            client_id,
            receiver,
            message,
        }) => {
            debug!(
                "私聊：发送给 {}, 内容长度: {}, client_id={}",
                receiver,
                message.len(),
                client_id
            );
            state
                .request
                .send_to_user_v2(session_id, client_id, receiver, &message)
                .await;
        }
        Ok(ClientMessage::SendGroupMessage {
            client_id,
            group_id,
            message,
        }) => {
            debug!(
                "群聊：群号 {}, 内容长度: {}, client_id={}",
                group_id,
                message.len(),
                client_id
            );
            state
                .request
                .send_to_group_v2(session_id, client_id, group_id, &message)
                .await;
        }
        Ok(ClientMessage::EditMessage {
            message_id,
            is_group,
            message,
        }) => {
            state
                .request
                .edit_message(session_id, message_id, is_group, &message)
                .await;
        }
        Ok(ClientMessage::RecallMessage {
            message_id,
            is_group,
        }) => {
            state
                .request
                .recall_message(session_id, message_id, is_group)
                .await;
        }
        Ok(ClientMessage::Typing { peer_id, is_group }) => {
            state
                .request
                .send_typing(session_id, peer_id, is_group)
                .await;
        }
        Err(e) => {
            error!(
                "会话 {} 二进制消息协议帧解析失败: {}",
                crate::utils::session_fingerprint(session_id),
                e
            );
        }
    }
}
