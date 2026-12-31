// src/session/mod.rs
#[cfg(not(feature = "session-redis"))]
pub mod memory;
#[cfg(not(feature = "session-redis"))]
pub use crate::session::memory::SessionConfig;
#[cfg(feature = "session-redis")]
pub mod redis;
#[cfg(feature = "session-redis")]
pub use crate::session::redis::SessionConfig;
use async_trait::async_trait;
use axum::extract::ws::Message;
use chrono::DateTime;
use dashmap::DashMap;
use serde::{Deserialize, Serialize};
use std::{
    collections::{HashMap, HashSet},
    net::IpAddr,
    sync::Arc,
};
use tokio::sync::mpsc::UnboundedSender;
use uchat_model::{RoleType, manager::UserSessionInfo};

#[derive(Debug, Clone, Deserialize, Serialize)]
pub struct SessionInfo {
    pub user_id: u32,
    pub created_at_secs: i64,
    pub created_at_nsecs: u32, // 用于存储创建时间的秒数
    pub ip: Option<IpAddr>,
    pub role: RoleType,
    #[serde(default)]
    pub device: Option<String>,
}
impl SessionInfo {
    // 转成带时区的 DateTime，用于格式化显示或序列化
    pub fn created_at_datetime(&self) -> chrono::DateTime<chrono::Utc> {
        DateTime::from_timestamp(self.created_at_secs, self.created_at_nsecs).unwrap()
    }
    // 为 SessionInfo 实现一个方法来转换成 UserSessionInfo
    pub fn to_pub(&self, session_id: String) -> UserSessionInfo {
        UserSessionInfo {
            session_id,
            user_id: self.user_id,
            created_at: self.created_at_datetime(),
            ip: self.ip.map(|ip| ip.to_string()),
        }
    }

    pub fn created_at_ms(&self) -> i64 {
        self.created_at_secs.saturating_mul(1000) + (self.created_at_nsecs / 1_000_000) as i64
    }
}

#[derive(Clone)]
pub struct SenderStore {
    inner: Arc<DashMap<String, (u32, UnboundedSender<Message>)>>,
    by_user: Arc<DashMap<u32, dashmap::DashSet<String>>>,
}

impl SenderStore {
    pub fn new() -> Self {
        Self {
            inner: Arc::new(DashMap::new()),
            by_user: Arc::new(DashMap::new()),
        }
    }

    pub fn insert(&self, user_id: u32, session_id: &str, sender: UnboundedSender<Message>) {
        self.inner.insert(session_id.to_string(), (user_id, sender));
        self.by_user
            .entry(user_id)
            .or_default()
            .insert(session_id.to_string());
    }

    pub fn remove(&self, session_id: &str) -> Option<UnboundedSender<Message>> {
        let removed = self.inner.remove(session_id);
        if let Some((_, (user_id, sender))) = removed {
            let _ = sender.send(Message::Close(None));
            let empty = if let Some(set) = self.by_user.get(&user_id) {
                set.remove(session_id);
                set.is_empty()
            } else {
                false
            };
            if empty {
                self.by_user.remove(&user_id);
            }
            Some(sender)
        } else {
            None
        }
    }

    pub fn send(&self, session_id: &str, msg: Message) {
        if let Some(entry) = self.inner.get(session_id) {
            let _ = entry.1.send(msg);
        }
    }

    pub fn send_to_user(&self, user_id: u32, msg: Message) {
        let Some(sessions) = self.by_user.get(&user_id) else {
            return;
        };
        let ids: Vec<String> = sessions.iter().map(|r| r.key().clone()).collect();
        drop(sessions);
        self.broadcast(&ids, msg);
    }

    /// 向多个用户批量投递（本地索引查找，不触发 Redis 查询）。
    pub fn send_to_users(&self, user_ids: &[u32], msg: Message) {
        for user_id in user_ids {
            self.send_to_user(*user_id, msg.clone());
        }
    }

    pub fn broadcast(&self, session_ids: &[String], msg: Message) {
        for session_id in session_ids {
            self.send(session_id, msg.clone());
        }
    }

    #[cfg_attr(feature = "session-redis", allow(dead_code))]
    pub fn contains(&self, session_id: &str) -> bool {
        self.inner.contains_key(session_id)
    }
}

#[async_trait]
pub trait SessionManagerTrait: Send + Sync {
    type Config: Send + Sync;

    async fn new_with_config(config: Self::Config) -> Arc<Self>
    where
        Self: Sized;

    async fn insert_session(
        &self,
        user_id: u32,
        session_id: String,
        ip: Option<IpAddr>,
        role: RoleType,
        device: Option<String>,
    );
    async fn check_session(&self, session_id: &str) -> Option<u32>;
    async fn check_session_role(&self, session_id: &str) -> Option<RoleType>;
    async fn get_sessions_by_user(&self, user_id: u32) -> Option<Vec<String>>;
    /// 列出用户的全部会话（含会话 ID 与元信息），默认空。
    async fn get_user_sessions(&self, _user_id: u32) -> Vec<(String, SessionInfo)> {
        Vec::new()
    }
    /// 批量判断用户是否在线（默认实现逐个查询，Redis 实现使用 pipeline）。
    async fn get_online_user_ids(&self, user_ids: &[u32]) -> HashSet<u32> {
        let mut online = HashSet::new();
        for &user_id in user_ids {
            if self
                .get_sessions_by_user(user_id)
                .await
                .is_some_and(|sessions| !sessions.is_empty())
            {
                online.insert(user_id);
            }
        }
        online
    }
    /// 判断用户是否有活跃 WebSocket 连接（用于离线推送，区别于仅持有登录会话）。
    async fn get_ws_online_user_ids(&self, user_ids: &[u32]) -> HashSet<u32> {
        let _ = user_ids;
        HashSet::new()
    }
    async fn register_sender(
        &self,
        user_id: u32,
        session_id: &str,
        sender: tokio::sync::mpsc::UnboundedSender<Message>,
    );
    async fn unregister_sender(&self, user_id: u32, session_id: &str);
    async fn delete_session(&self, session_id: &str);
    async fn send_to_user(&self, user_id: u32, msg: Message);
    /// 向多个用户批量投递消息；默认逐个调用 send_to_user，本地/Redis 实现可覆盖为本地索引批量分发。
    async fn send_to_users(&self, user_ids: &[u32], msg: Message) {
        for user_id in user_ids {
            self.send_to_user(*user_id, msg.clone()).await;
        }
    }
    async fn send_to_session(&self, session_id: &str, msg: Message);
    async fn get_all_online_users_tree(&self) -> HashMap<u32, Vec<(String, SessionInfo)>>;
    async fn health_check(&self) -> bool {
        true
    }
}

/// 工厂函数，根据 feature 选择 SessionManager 实现
pub async fn create_session_manager(
    config: SessionConfig,
) -> Arc<dyn SessionManagerTrait<Config = SessionConfig>> {
    #[cfg(not(feature = "session-redis"))]
    {
        let manager = memory::SessionManager::new_with_config(config).await;
        manager
    }

    // session-redis 分支:
    #[cfg(feature = "session-redis")]
    {
        redis::RedisSessionManager::new_with_config(config).await
    }
}
