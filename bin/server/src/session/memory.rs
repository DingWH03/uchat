use super::{SenderStore, SessionManagerTrait};
use crate::session::SessionInfo;
use async_trait::async_trait;
use axum::extract::ws::Message;
use dashmap::{DashMap, DashSet};
use std::collections::HashMap;
use std::net::IpAddr;
use std::sync::Arc;
use tokio::sync::mpsc::UnboundedSender;
use uchat_model::RoleType;

pub struct SessionConfig {
    pub expire_secs: i64,
}

pub struct SessionManager {
    sessions: DashMap<String, SessionInfo>,
    user_index: DashMap<u32, DashSet<String>>,
    senders: SenderStore,
    expire_secs: i64,
}

impl SessionManager {
    fn is_expired(&self, info: &SessionInfo) -> bool {
        if self.expire_secs <= 0 {
            return false;
        }
        let created = info.created_at_secs;
        chrono::Utc::now().timestamp().saturating_sub(created) > self.expire_secs
    }

    fn cleanup_expired(&self) {
        let expired: Vec<(String, u32)> = self
            .sessions
            .iter()
            .filter(|entry| self.is_expired(entry.value()))
            .map(|entry| (entry.key().clone(), entry.value().user_id))
            .collect();
        for (session_id, user_id) in expired {
            self.sessions.remove(&session_id);
            if let Some(set) = self.user_index.get(&user_id) {
                set.remove(&session_id);
            }
            self.senders.remove(&session_id);
        }
    }
}

#[async_trait]
impl SessionManagerTrait for SessionManager {
    type Config = SessionConfig;

    async fn new_with_config(config: Self::Config) -> Arc<Self> {
        let manager = Arc::new(Self {
            sessions: DashMap::new(),
            user_index: DashMap::new(),
            senders: SenderStore::new(),
            expire_secs: config.expire_secs,
        });
        let weak = Arc::downgrade(&manager);
        tokio::spawn(async move {
            let mut ticker = tokio::time::interval(std::time::Duration::from_secs(60));
            ticker.tick().await;
            loop {
                ticker.tick().await;
                let Some(manager) = weak.upgrade() else {
                    break;
                };
                manager.cleanup_expired();
            }
        });
        manager
    }
    async fn insert_session(
        &self,
        user_id: u32,
        session_id: String,
        ip: Option<IpAddr>,
        role: RoleType,
        device: Option<String>,
    ) {
        self.sessions.insert(
            session_id.clone(),
            SessionInfo {
                user_id,
                created_at_secs: chrono::Utc::now().timestamp(),
                created_at_nsecs: chrono::Utc::now().timestamp_subsec_nanos(),
                ip,
                role,
                device,
            },
        );
        self.user_index
            .entry(user_id)
            .or_insert_with(DashSet::new)
            .insert(session_id);
    }

    async fn check_session(&self, session_id: &str) -> Option<u32> {
        let user_id = self.sessions.get(session_id).map(|s| s.user_id)?;
        let expired = self
            .sessions
            .get(session_id)
            .is_some_and(|s| self.is_expired(&s));
        if expired {
            self.delete_session(session_id).await;
            return None;
        }
        Some(user_id)
    }

    async fn check_session_role(&self, session_id: &str) -> Option<RoleType> {
        let role = self.sessions.get(session_id).map(|s| s.role)?;
        let expired = self
            .sessions
            .get(session_id)
            .is_some_and(|s| self.is_expired(&s));
        if expired {
            self.delete_session(session_id).await;
            return None;
        }
        Some(role)
    }

    async fn get_sessions_by_user(&self, user_id: u32) -> Option<Vec<String>> {
        self.cleanup_expired();
        self.user_index
            .get(&user_id)
            .map(|set| set.iter().map(|r| r.key().clone()).collect())
    }

    async fn get_user_sessions(&self, user_id: u32) -> Vec<(String, SessionInfo)> {
        self.cleanup_expired();
        let Some(ids) = self
            .user_index
            .get(&user_id)
            .map(|set| set.iter().map(|r| r.key().clone()).collect::<Vec<_>>())
        else {
            return Vec::new();
        };
        ids.into_iter()
            .filter_map(|id| {
                self.sessions
                    .get(&id)
                    .map(|info| (id.clone(), info.clone()))
            })
            .collect()
    }

    async fn get_ws_online_user_ids(&self, user_ids: &[u32]) -> std::collections::HashSet<u32> {
        user_ids
            .iter()
            .copied()
            .filter(|user_id| {
                self.user_index.get(user_id).is_some_and(|sessions| {
                    sessions
                        .iter()
                        .any(|session_id| self.senders.contains(session_id.key()))
                })
            })
            .collect()
    }

    async fn register_sender(
        &self,
        user_id: u32,
        session_id: &str,
        sender: UnboundedSender<Message>,
    ) {
        self.senders.insert(user_id, session_id, sender);
    }

    async fn unregister_sender(&self, _user_id: u32, session_id: &str) {
        if let Some(sender) = self.senders.remove(session_id) {
            let _ = sender.send(Message::Close(None));
        }
    }

    async fn delete_session(&self, session_id: &str) {
        // 阶段一：尝试从 sessions 中移除会话，并记录相关 user_id
        let user_id = self.sessions.remove(session_id).map(|(_, session)| {
            self.senders.remove(session_id);
            session.user_id
        });

        // 阶段二：如果有 user_id，则从 user_index 中移除 session_id
        if let Some(user_id) = user_id {
            // 注意：不嵌套访问 DashMap，防止死锁
            let should_remove_user_index = {
                if let Some(set) = self.user_index.get_mut(&user_id) {
                    set.remove(session_id);
                    set.is_empty()
                } else {
                    false
                }
            };

            // 如果用户不再拥有任何会话，则移除 user_index 映射
            if should_remove_user_index {
                self.user_index.remove(&user_id);
            }
        }
    }

    async fn send_to_user(&self, user_id: u32, msg: Message) {
        self.senders.send_to_user(user_id, msg);
    }

    async fn send_to_users(&self, user_ids: &[u32], msg: Message) {
        self.senders.send_to_users(user_ids, msg);
    }

    async fn send_to_session(&self, session_id: &str, msg: Message) {
        self.senders.send(session_id, msg);
    }

    async fn get_all_online_users_tree(&self) -> HashMap<u32, Vec<(String, SessionInfo)>> {
        self.cleanup_expired();
        let mut map: HashMap<u32, Vec<(String, SessionInfo)>> = HashMap::new();
        for entry in self.sessions.iter() {
            map.entry(entry.user_id)
                .or_default()
                .push((entry.key().clone(), entry.clone()));
        }
        map
    }
}
