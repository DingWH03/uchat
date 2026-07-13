mod handler;

use std::sync::Arc;
use tokio::sync::{Mutex, mpsc};
use futures_util::{SinkExt, StreamExt};
use tokio_tungstenite::tungstenite::Message;
use tokio_tungstenite::client_async;
use tokio::net::TcpStream;
use url::Url;
use std::net::ToSocketAddrs;

use uchat_model::message::ClientMessage;
use uchat_model::frame::FrameCodec;
use crate::state::AppState;
use crate::storage::Storage;

pub struct WsClient {
    tx: mpsc::Sender<ClientMessage>,
    shutdown_tx: mpsc::Sender<()>,
}

impl WsClient {
    pub async fn connect(ws_url: &str, session_id: &str) -> anyhow::Result<Self> {
        let url = Url::parse(ws_url)?;
        let host = url.host_str().ok_or_else(|| anyhow::anyhow!("no host in url"))?;
        let port = url.port_or_known_default().unwrap_or(80);
        let addr = format!("{}:{}", host, port)
            .to_socket_addrs()?
            .next()
            .ok_or_else(|| anyhow::anyhow!("no address resolved"))?;

        let stream = TcpStream::connect(&addr).await?;

        let mut req = tokio_tungstenite::tungstenite::client::IntoClientRequest::into_client_request(
            ws_url,
        )?;
        req.headers_mut().insert(
            "Cookie",
            format!("session_id={}", session_id).parse()?,
        );

        let (ws_stream, _) = client_async(req, stream).await?;

        let (write, read) = ws_stream.split();
        let (tx, rx) = mpsc::channel::<ClientMessage>(128);
        let (shutdown_tx, shutdown_rx) = mpsc::channel::<()>(1);

        let write = Arc::new(Mutex::new(write));
        let write_clone = write.clone();

        tokio::spawn(Self::write_loop(write_clone, rx, shutdown_rx));
        tokio::spawn(Self::read_loop(read, write));

        Ok(Self { tx, shutdown_tx })
    }

    async fn write_loop(
        write: Arc<Mutex<futures_util::stream::SplitSink<tokio_tungstenite::WebSocketStream<TcpStream>, Message>>>,
        mut rx: mpsc::Receiver<ClientMessage>,
        mut shutdown_rx: mpsc::Receiver<()>,
    ) {
        let mut heartbeat_interval = tokio::time::interval(tokio::time::Duration::from_secs(30));
        loop {
            tokio::select! {
                Some(msg) = rx.recv() => {
                    let bytes = msg.to_frame().unwrap_or_default();
                    let mut w = write.lock().await;
                    if let Err(e) = w.send(Message::Binary(bytes.into())).await {
                        log::error!("ws send error: {}", e);
                        break;
                    }
                }
                _ = heartbeat_interval.tick() => {
                    let mut w = write.lock().await;
                    if let Err(e) = w.send(Message::Ping("ping".into())).await {
                        log::error!("ws heartbeat error: {}", e);
                        break;
                    }
                }
                _ = shutdown_rx.recv() => {
                    break;
                }
            }
        }
    }

    async fn read_loop(
        read: futures_util::stream::SplitStream<tokio_tungstenite::WebSocketStream<TcpStream>>,
        _write: Arc<Mutex<futures_util::stream::SplitSink<tokio_tungstenite::WebSocketStream<TcpStream>, Message>>>,
    ) {
        let mut read = read;
        while let Some(msg) = read.next().await {
            match msg {
                Ok(Message::Binary(data)) => {
                    handler::handle_binary_message(&data).await;
                }
                Ok(Message::Text(text)) => {
                    log::info!("ws text: {}", text);
                }
                Ok(Message::Close(_)) => {
                    log::info!("ws closed by server");
                    break;
                }
                Ok(_) => {}
                Err(e) => {
                    log::error!("ws read error: {}", e);
                    break;
                }
            }
        }
    }

    pub async fn send_private_message(&self, receiver: u32, message: &str) -> anyhow::Result<()> {
        let msg = ClientMessage::SendMessage {
            receiver,
            message: message.to_string(),
        };
        self.tx.send(msg).await?;
        Ok(())
    }

    pub async fn send_group_message(&self, group_id: u32, message: &str) -> anyhow::Result<()> {
        let msg = ClientMessage::SendGroupMessage {
            group_id,
            message: message.to_string(),
        };
        self.tx.send(msg).await?;
        Ok(())
    }

    pub async fn start(&self, _state: Arc<Mutex<AppState>>, _storage: Storage) {
        // Future: register message callbacks here
    }

    pub async fn close(&self) {
        let _ = self.shutdown_tx.send(()).await;
    }
}
