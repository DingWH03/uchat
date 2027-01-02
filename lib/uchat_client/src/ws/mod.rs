mod handler;

use std::sync::Arc;
use std::time::Duration;

use futures_util::{SinkExt, StreamExt};
use tokio::net::TcpStream;
use tokio::sync::{Mutex, broadcast, mpsc, watch};
use tokio_tungstenite::tungstenite::client::IntoClientRequest;
use tokio_tungstenite::tungstenite::http::HeaderValue;
use tokio_tungstenite::tungstenite::{Error as WsError, Message};
use tokio_tungstenite::{
    Connector, MaybeTlsStream, WebSocketStream, connect_async_tls_with_config,
};

use uchat_model::frame::FrameCodec;
use uchat_model::message::{ClientMessage, MAX_MESSAGE_BYTES};

use crate::event::ClientEvent;
use crate::state::AppState;
use crate::storage::Storage;
use handler::WsContext;

const CONNECT_TIMEOUT: Duration = Duration::from_secs(10);
const HEARTBEAT_INTERVAL: Duration = Duration::from_secs(30);

pub struct WsClient {
    tx: mpsc::Sender<ClientMessage>,
    shutdown_tx: watch::Sender<bool>,
    closed: watch::Receiver<bool>,
}

async fn wait_shutdown(rx: &mut watch::Receiver<bool>) {
    if *rx.borrow() {
        return;
    }
    let _ = rx.wait_for(|v| *v).await;
}

impl WsClient {
    pub async fn connect(
        ws_url: &str,
        session_id: &str,
        state: Arc<Mutex<AppState>>,
        storage: Storage,
        events: broadcast::Sender<ClientEvent>,
    ) -> anyhow::Result<Self> {
        let mut req = IntoClientRequest::into_client_request(ws_url)?;
        req.headers_mut().insert(
            "Cookie",
            HeaderValue::from_str(&format!("session_id={}", session_id))?,
        );
        req.headers_mut().insert(
            "x-uchat-client-version",
            HeaderValue::from_static(uchat_model::version::RELEASE_VERSION),
        );
        req.headers_mut().insert(
            "x-uchat-protocol-version",
            HeaderValue::from_str(&uchat_model::frame::VERSION.to_string())?,
        );

        let connector = if ws_url.starts_with("wss://") {
            let extra_ca = crate::tls::default_extra_ca_paths(Some(storage.data_dir()));
            let tls_config = crate::tls::build_client_config(&extra_ca, &[b"http/1.1"])?;
            Some(Connector::Rustls(Arc::new(tls_config)))
        } else {
            None
        };
        let (ws_stream, _) = tokio::time::timeout(
            CONNECT_TIMEOUT,
            connect_async_tls_with_config(req, None, false, connector),
        )
        .await
        .map_err(|_| anyhow::anyhow!("websocket connect timeout"))??;

        let my_user_id = state.lock().await.user_id.unwrap_or(0);

        let ctx = Arc::new(WsContext {
            state,
            storage,
            events,
            my_user_id,
        });

        let (write, read) = ws_stream.split();
        let (tx, rx) = mpsc::channel::<ClientMessage>(128);
        let (shutdown_tx, shutdown_rx) = watch::channel(false);
        let (closed_tx, closed_rx) = watch::channel(false);

        tokio::spawn(Self::write_loop(
            write,
            rx,
            shutdown_rx.clone(),
            closed_tx.clone(),
        ));
        tokio::spawn(Self::read_loop(read, ctx, shutdown_rx, closed_tx));

        Ok(Self {
            tx,
            shutdown_tx,
            closed: closed_rx,
        })
    }

    async fn write_loop(
        mut write: futures_util::stream::SplitSink<
            WebSocketStream<MaybeTlsStream<TcpStream>>,
            Message,
        >,
        mut rx: mpsc::Receiver<ClientMessage>,
        mut shutdown_rx: watch::Receiver<bool>,
        closed_tx: watch::Sender<bool>,
    ) {
        let mut heartbeat = tokio::time::interval_at(
            tokio::time::Instant::now() + HEARTBEAT_INTERVAL,
            HEARTBEAT_INTERVAL,
        );
        loop {
            if *shutdown_rx.borrow() {
                let _ = write.send(Message::Close(None)).await;
                break;
            }
            tokio::select! {
                biased;
                _ = wait_shutdown(&mut shutdown_rx) => {
                    let _ = write.send(Message::Close(None)).await;
                    break;
                }
                msg = rx.recv() => {
                    let Some(msg) = msg else { break; };
                    let bytes = match msg.to_frame() {
                        Ok(bytes) => bytes,
                        Err(e) => {
                            log::error!("ws encode error: {}", e);
                            continue;
                        }
                    };
                    let send_res = tokio::select! {
                        _ = wait_shutdown(&mut shutdown_rx) => break,
                        res = write.send(Message::Binary(bytes.into())) => res,
                    };
                    if let Err(e) = send_res {
                        log::warn!("ws send error: {}", e);
                        break;
                    }
                }
                _ = heartbeat.tick() => {
                    let send_res = tokio::select! {
                        _ = wait_shutdown(&mut shutdown_rx) => break,
                        res = write.send(Message::Ping("ping".into())) => res,
                    };
                    if let Err(e) = send_res {
                        log::warn!("ws heartbeat error: {}", e);
                        break;
                    }
                }
            }
        }
        closed_tx.send_replace(true);
    }

    async fn read_loop(
        mut read: futures_util::stream::SplitStream<WebSocketStream<MaybeTlsStream<TcpStream>>>,
        ctx: Arc<WsContext>,
        mut shutdown_rx: watch::Receiver<bool>,
        closed_tx: watch::Sender<bool>,
    ) {
        loop {
            if *shutdown_rx.borrow() {
                break;
            }
            let next = tokio::select! {
                biased;
                _ = wait_shutdown(&mut shutdown_rx) => break,
                msg = read.next() => msg,
            };
            match next {
                Some(Ok(Message::Binary(data))) => {
                    handler::handle_binary_message(&data, &ctx).await;
                }
                Some(Ok(Message::Text(text))) => {
                    log::warn!(
                        "ws 收到不支持的文本消息 ({} 字节)，仅支持二进制协议帧",
                        text.len()
                    );
                }
                Some(Ok(Message::Close(frame))) => {
                    log::info!("ws closed by server: {:?}", frame);
                    break;
                }
                Some(Ok(_)) => {}
                Some(Err(e)) => {
                    log::warn!("ws read error: {}", e);
                    break;
                }
                None => break,
            }
        }
        closed_tx.send_replace(true);
    }

    pub async fn wait_closed(&self) {
        let mut closed = self.closed.clone();
        let _ = closed.wait_for(|v| *v).await;
    }

    pub fn is_auth_failure(err: &anyhow::Error) -> bool {
        for cause in err.chain() {
            if let Some(WsError::Http(resp)) = cause.downcast_ref::<WsError>() {
                return matches!(resp.status().as_u16(), 401 | 403);
            }
        }
        false
    }

    pub async fn send_private_message(
        &self,
        client_id: u64,
        receiver: u32,
        message: &str,
    ) -> anyhow::Result<()> {
        self.send_private_message_with_reply(client_id, receiver, message, None)
            .await
    }

    pub async fn send_private_message_with_reply(
        &self,
        client_id: u64,
        receiver: u32,
        message: &str,
        reply_to_message_id: Option<u64>,
    ) -> anyhow::Result<()> {
        if message.len() > MAX_MESSAGE_BYTES {
            anyhow::bail!(
                "message too long: {} > {}",
                message.len(),
                MAX_MESSAGE_BYTES
            );
        }
        let msg = ClientMessage::SendMessage {
            client_id,
            receiver,
            message: message.to_string(),
            reply_to_message_id,
        };
        self.tx.send(msg).await?;
        Ok(())
    }

    pub async fn send_group_message(
        &self,
        client_id: u64,
        group_id: u32,
        message: &str,
    ) -> anyhow::Result<()> {
        self.send_group_message_with_meta(client_id, group_id, message, None, &[])
            .await
    }

    pub async fn send_group_message_with_meta(
        &self,
        client_id: u64,
        group_id: u32,
        message: &str,
        reply_to_message_id: Option<u64>,
        mentions: &[u32],
    ) -> anyhow::Result<()> {
        if message.len() > MAX_MESSAGE_BYTES {
            anyhow::bail!(
                "message too long: {} > {}",
                message.len(),
                MAX_MESSAGE_BYTES
            );
        }
        let msg = ClientMessage::SendGroupMessage {
            client_id,
            group_id,
            message: message.to_string(),
            reply_to_message_id,
            mentions: mentions.to_vec(),
        };
        self.tx.send(msg).await?;
        Ok(())
    }

    pub async fn send_edit_message(
        &self,
        message_id: u64,
        is_group: bool,
        message: &str,
    ) -> anyhow::Result<()> {
        if message.len() > MAX_MESSAGE_BYTES {
            anyhow::bail!(
                "message too long: {} > {}",
                message.len(),
                MAX_MESSAGE_BYTES
            );
        }
        self.tx
            .send(ClientMessage::EditMessage {
                message_id,
                is_group,
                message: message.to_string(),
            })
            .await?;
        Ok(())
    }

    pub async fn send_recall_message(&self, message_id: u64, is_group: bool) -> anyhow::Result<()> {
        self.tx
            .send(ClientMessage::RecallMessage {
                message_id,
                is_group,
            })
            .await?;
        Ok(())
    }

    pub async fn send_typing(&self, peer_id: u32, is_group: bool) -> anyhow::Result<()> {
        self.tx
            .send(ClientMessage::Typing { peer_id, is_group })
            .await?;
        Ok(())
    }

    pub async fn close(&self) {
        self.shutdown_tx.send_replace(true);
    }
}

impl Drop for WsClient {
    fn drop(&mut self) {
        self.shutdown_tx.send_replace(true);
    }
}
