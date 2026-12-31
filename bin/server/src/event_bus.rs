//! 跨实例事件/消息广播总线。
//!
//! 单实例（未启用 redis-support feature）时仅做本地投递；启用 Redis 后通过
//! Redis Pub/Sub 将同一帧广播给其他实例，由各实例用本地在线索引批量投递。
use std::sync::Arc;
use std::time::Instant;

use axum::extract::ws::Message;
#[cfg(feature = "redis-support")]
use log::{debug, warn};
#[cfg(feature = "redis-support")]
use serde::{Deserialize, Serialize};

use crate::metrics::METRICS;
use crate::session::{SessionConfig, SessionManagerTrait};

#[cfg(feature = "redis-support")]
const EVENT_CHANNEL: &str = "uchat:ws:broadcast";

#[cfg(feature = "redis-support")]
#[derive(Clone, Serialize, Deserialize)]
struct BroadcastEnvelope {
    origin: String,
    recipients: Vec<u32>,
    frame: Vec<u8>,
}

#[derive(Clone)]
pub struct EventBus {
    #[cfg(feature = "redis-support")]
    instance_id: String,
    #[cfg(feature = "redis-support")]
    redis: Option<RedisBus>,
}

#[cfg(feature = "redis-support")]
#[derive(Clone)]
struct RedisBus {
    publisher: crate::redis::RedisClient,
    client: redis::Client,
    channel: String,
}

impl EventBus {
    pub fn local() -> Self {
        Self {
            #[cfg(feature = "redis-support")]
            instance_id: uuid::Uuid::new_v4().to_string(),
            #[cfg(feature = "redis-support")]
            redis: None,
        }
    }

    pub async fn from_url(url: &str) -> anyhow::Result<Self> {
        #[allow(unused_mut)]
        let mut bus = Self::local();
        #[cfg(feature = "redis-support")]
        {
            let publisher = crate::redis::RedisClient::new(url).await?;
            let client = redis::Client::open(url)?;
            bus.redis = Some(RedisBus {
                publisher,
                client,
                channel: EVENT_CHANNEL.to_string(),
            });
            debug!("跨实例广播总线已连接 Redis");
        }
        #[cfg(not(feature = "redis-support"))]
        {
            let _ = url;
        }
        Ok(bus)
    }

    /// 向目标用户集合广播二进制协议帧：本地批量投递，并向其他实例发布一次 Pub/Sub。
    pub async fn broadcast_frame(
        &self,
        sessions: &Arc<dyn SessionManagerTrait<Config = SessionConfig>>,
        recipients: &[u32],
        frame: Vec<u8>,
    ) {
        if recipients.is_empty() {
            return;
        }
        let start = Instant::now();
        let msg = Message::Binary(frame.clone().into());
        sessions.send_to_users(recipients, msg).await;
        METRICS.broadcast(recipients.len(), start.elapsed().as_millis() as u64);

        #[cfg(feature = "redis-support")]
        if let Some(redis) = &self.redis {
            let envelope = BroadcastEnvelope {
                origin: self.instance_id.clone(),
                recipients: recipients.to_vec(),
                frame,
            };
            match serde_json::to_string(&envelope) {
                Ok(payload) => {
                    if let Err(e) = redis.publisher.publish(&redis.channel, &payload).await {
                        warn!("发布跨实例广播失败: {}", e);
                    }
                }
                Err(e) => warn!("序列化跨实例广播失败: {}", e),
            }
        }
    }

    /// 启动 Redis 订阅任务，接收其他实例发布的广播并批量投递给本机会话。
    pub fn spawn_subscriber(&self, sessions: Arc<dyn SessionManagerTrait<Config = SessionConfig>>) {
        #[cfg(feature = "redis-support")]
        if let Some(redis) = self.redis.clone() {
            let instance_id = self.instance_id.clone();
            tokio::spawn(async move {
                use futures::StreamExt;
                loop {
                    match redis.client.get_async_pubsub().await {
                        Ok(mut pubsub) => {
                            if let Err(e) = pubsub.subscribe(&redis.channel).await {
                                warn!("订阅跨实例广播频道失败: {}", e);
                                tokio::time::sleep(std::time::Duration::from_secs(1)).await;
                                continue;
                            }
                            debug!("已订阅跨实例广播频道");
                            let mut stream = pubsub.on_message();
                            while let Some(msg) = stream.next().await {
                                let payload: String = match msg.get_payload() {
                                    Ok(p) => p,
                                    Err(e) => {
                                        warn!("读取跨实例广播消息失败: {}", e);
                                        continue;
                                    }
                                };
                                let envelope: BroadcastEnvelope =
                                    match serde_json::from_str(&payload) {
                                        Ok(env) => env,
                                        Err(e) => {
                                            warn!("解析跨实例广播消息失败: {}", e);
                                            continue;
                                        }
                                    };
                                if envelope.origin == instance_id {
                                    continue;
                                }
                                let frame_msg = Message::Binary(envelope.frame.into());
                                sessions
                                    .send_to_users(&envelope.recipients, frame_msg)
                                    .await;
                            }
                        }
                        Err(e) => warn!("连接跨实例广播订阅失败: {}", e),
                    }
                    tokio::time::sleep(std::time::Duration::from_secs(1)).await;
                }
            });
        }
        #[cfg(not(feature = "redis-support"))]
        {
            let _ = sessions;
        }
    }
}
