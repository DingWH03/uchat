use async_trait::async_trait;
use axum::extract::ws::Message;
use chrono::Utc;
use std::net::IpAddr;
use std::{collections::HashMap, sync::Arc};
use tokio::sync::mpsc::UnboundedSender;

use crate::redis::SharedRedis;
use crate::session::{SenderStore, SessionInfo, SessionManagerTrait};
use uchat_model::RoleType;

pub struct SessionConfig {
    pub redis: SharedRedis,
    pub session_expire_secs: i64,
}

pub struct RedisSessionManager {
    redis: SharedRedis,
    sender_store: SenderStore,
    expire_secs: i64,
}

#[async_trait]
impl SessionManagerTrait for RedisSessionManager {
    type Config = SessionConfig;

    async fn new_with_config(config: Self::Config) -> Arc<Self> {
        Arc::new(Self {
            redis: config.redis,
            sender_store: SenderStore::new(),
            expire_secs: config.session_expire_secs,
        })
    }

    async fn insert_session(
        &self,
        user_id: u32,
        session_id: String,
        ip: Option<IpAddr>,
        role: RoleType,
        device: Option<String>,
    ) {
        let session = SessionInfo {
            user_id,
            created_at_secs: Utc::now().timestamp(),
            created_at_nsecs: Utc::now().timestamp_subsec_nanos(),
            ip,
            role,
            device,
        };
        let session_json = serde_json::to_string(&session).unwrap();
        let _ = self
            .redis
            .set_with_expire(
                &format!("session:{}", session_id),
                &session_json,
                self.expire_secs,
            )
            .await;
        let _ = self
            .redis
            .sadd(&format!("user_sessions:{}", user_id), &session_id)
            .await;
    }

    async fn check_session(&self, session_id: &str) -> Option<u32> {
        let key = format!("session:{}", session_id);
        let result = self
            .redis
            .get_and_refresh(&key, self.expire_secs)
            .await
            .ok()
            .flatten()?;
        let session: SessionInfo = serde_json::from_str(&result).ok()?;
        Some(session.user_id)
    }

    async fn check_session_role(&self, session_id: &str) -> Option<RoleType> {
        let key = format!("session:{}", session_id);
        let result = self
            .redis
            .get_and_refresh(&key, self.expire_secs)
            .await
            .ok()
            .flatten()?;
        let session: SessionInfo = serde_json::from_str(&result).ok()?;
        Some(session.role)
    }

    async fn get_sessions_by_user(&self, user_id: u32) -> Option<Vec<String>> {
        let session_ids = self
            .redis
            .smembers(&format!("user_sessions:{}", user_id))
            .await
            .ok()?;
        let session_keys: Vec<String> = session_ids
            .iter()
            .map(|id| format!("session:{}", id))
            .collect();

        let values = self.redis.mget(&session_keys).await.ok()?;

        // 仅保留那些真的还在 Redis 的 session
        let valid_sessions: Vec<String> = session_ids
            .into_iter()
            .zip(values)
            .filter_map(|(sid, val)| if val.is_some() { Some(sid) } else { None })
            .collect();

        if valid_sessions.is_empty() {
            None
        } else {
            Some(valid_sessions)
        }
    }

    async fn get_user_sessions(&self, user_id: u32) -> Vec<(String, SessionInfo)> {
        let Ok(session_ids) = self
            .redis
            .smembers(&format!("user_sessions:{}", user_id))
            .await
        else {
            return Vec::new();
        };
        if session_ids.is_empty() {
            return Vec::new();
        }
        let keys: Vec<String> = session_ids
            .iter()
            .map(|id| format!("session:{}", id))
            .collect();
        let Ok(values) = self.redis.mget(&keys).await else {
            return Vec::new();
        };
        session_ids
            .into_iter()
            .zip(values)
            .filter_map(|(id, val)| {
                let info = serde_json::from_str::<SessionInfo>(&val?).ok()?;
                Some((id, info))
            })
            .collect()
    }

    async fn get_online_user_ids(&self, user_ids: &[u32]) -> std::collections::HashSet<u32> {
        const BATCH_SIZE: usize = 200;
        let mut online = std::collections::HashSet::new();
        for chunk in user_ids.chunks(BATCH_SIZE) {
            let keys: Vec<String> = chunk
                .iter()
                .map(|id| format!("user_sessions:{}", id))
                .collect();
            match self.redis.smembers_batch(&keys).await {
                Ok(results) => {
                    for (user_id, sessions) in chunk.iter().zip(results) {
                        if !sessions.is_empty() {
                            online.insert(*user_id);
                        }
                    }
                }
                Err(e) => {
                    log::warn!("批量查询在线用户失败: {}", e);
                }
            }
        }
        online
    }

    async fn get_ws_online_user_ids(&self, user_ids: &[u32]) -> std::collections::HashSet<u32> {
        const BATCH_SIZE: usize = 200;
        let mut online = std::collections::HashSet::new();
        for chunk in user_ids.chunks(BATCH_SIZE) {
            let keys: Vec<String> = chunk.iter().map(|id| format!("ws_online:{}", id)).collect();
            match self.redis.smembers_batch(&keys).await {
                Ok(results) => {
                    for (user_id, sessions) in chunk.iter().zip(results) {
                        if !sessions.is_empty() {
                            online.insert(*user_id);
                        }
                    }
                }
                Err(e) => log::warn!("批量查询 WebSocket 在线用户失败: {}", e),
            }
        }
        online
    }

    async fn register_sender(
        &self,
        user_id: u32,
        session_id: &str,
        sender: UnboundedSender<Message>,
    ) {
        self.sender_store.insert(user_id, session_id, sender);
        if let Err(e) = self
            .redis
            .sadd(&format!("ws_online:{}", user_id), session_id)
            .await
        {
            log::warn!("记录 WebSocket 在线状态失败: {}", e);
        }
    }

    async fn unregister_sender(&self, user_id: u32, session_id: &str) {
        if let Some(sender) = self.sender_store.remove(session_id) {
            let _ = sender.send(Message::Close(None));
        }
        if let Err(e) = self
            .redis
            .srem(&format!("ws_online:{}", user_id), session_id)
            .await
        {
            log::warn!("清理 WebSocket 在线状态失败: {}", e);
        }
    }

    async fn delete_session(&self, session_id: &str) {
        if let Some(result) = self
            .redis
            .get(&format!("session:{}", session_id))
            .await
            .ok()
            .flatten()
        {
            let session: SessionInfo = serde_json::from_str(&result).unwrap();
            let _ = self.redis.del(&format!("session:{}", session_id)).await;
            let _ = self
                .redis
                .srem(&format!("user_sessions:{}", session.user_id), session_id)
                .await;
            let _ = self
                .redis
                .srem(&format!("ws_online:{}", session.user_id), session_id)
                .await;
            self.sender_store.remove(session_id);
        }
    }

    async fn send_to_user(&self, user_id: u32, msg: Message) {
        // 仅投递到本实例连接；跨实例由 EventBus 单次 Pub/Sub 分发。
        self.sender_store.send_to_user(user_id, msg);
    }

    async fn send_to_users(&self, user_ids: &[u32], msg: Message) {
        self.sender_store.send_to_users(user_ids, msg);
    }

    async fn send_to_session(&self, session_id: &str, msg: Message) {
        self.sender_store.send(session_id, msg);
    }

    async fn get_all_online_users_tree(&self) -> HashMap<u32, Vec<(String, SessionInfo)>> {
        let mut result: HashMap<u32, Vec<(String, SessionInfo)>> = HashMap::new();

        if let Ok(keys) = self.redis.scan_keys("user_sessions:*").await {
            for key in keys {
                if let Some(user_id_str) = key.strip_prefix("user_sessions:")
                    && let Ok(user_id) = user_id_str.parse::<u32>()
                    && let Ok(session_ids) = self.redis.smembers(&key).await
                {
                    let full_keys: Vec<String> = session_ids
                        .iter()
                        .map(|id| format!("session:{}", id))
                        .collect();
                    if let Ok(sessions_json) = self.redis.mget(&full_keys).await {
                        for (session_id, json_opt) in session_ids.iter().zip(sessions_json) {
                            if let Some(json) = json_opt
                                && let Ok(info) = serde_json::from_str::<SessionInfo>(&json)
                            {
                                result
                                    .entry(user_id)
                                    .or_default()
                                    .push((session_id.clone(), info));
                            }
                        }
                    }
                }
            }
        }

        result
    }

    async fn health_check(&self) -> bool {
        self.redis.ping().await.is_ok()
    }
}
