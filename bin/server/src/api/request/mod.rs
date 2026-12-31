mod friend;
mod group;
mod message;
mod notification;
mod push;
mod session;
mod user;
pub(crate) mod utils;

use crate::cache::CacheConfig;
use crate::cache::CacheManagerTrait;
use crate::db::DB;
use crate::event_bus::EventBus;
use crate::push::PushService;
use crate::session::SessionConfig;
use crate::session::SessionManagerTrait;
use crate::storage::ObjectStorage;
use log::error;
use std::sync::Arc;
use uchat_model::{ContactList, request::RequestResponse};

pub struct Request {
    db: Arc<dyn DB>,
    sessions: Arc<dyn SessionManagerTrait<Config = SessionConfig>>,
    storage: Arc<dyn ObjectStorage + Send + Sync>,
    cache: Arc<dyn CacheManagerTrait<Config = CacheConfig>>, // 添加缓存管理器
    pub(crate) login_limiter: Arc<dyn crate::security::LoginRateLimitBackend>,
    pub(crate) event_bus: EventBus,
    pub(crate) push: PushService,
}

impl Request {
    pub fn new(
        db: Arc<dyn DB>,
        sessions: Arc<dyn SessionManagerTrait<Config = SessionConfig>>,
        storage: Arc<dyn ObjectStorage + Send + Sync>,
        cache: Arc<dyn CacheManagerTrait<Config = CacheConfig>>,
        event_bus: EventBus,
        push: PushService,
        login_limiter: Arc<dyn crate::security::LoginRateLimitBackend>,
    ) -> Self {
        Self {
            db,
            sessions,
            storage,
            cache,
            login_limiter,
            event_bus,
            push,
        }
    }

    /// 并发获取好友与群组列表，减少远程数据库往返延迟。
    pub async fn get_contact_list(&self, user_id: u32) -> RequestResponse<ContactList> {
        let (friends_res, groups_res) =
            tokio::join!(self.db.get_friends(user_id), self.db.get_groups(user_id));
        let friends = match friends_res {
            Ok(friends) => friends,
            Err(e) => {
                error!("获取好友列表失败: {}", e);
                return RequestResponse::err("服务器内部错误");
            }
        };
        let groups = match groups_res {
            Ok(groups) => groups,
            Err(e) => {
                error!("获取群组列表失败: {}", e);
                return RequestResponse::err("服务器内部错误");
            }
        };
        RequestResponse::ok("获取成功", ContactList { friends, groups })
    }

    /// 对ping请求的响应
    pub async fn ping(&self) -> RequestResponse<()> {
        RequestResponse::ok("pong", ())
    }

    /// 简单健康检查响应（保持字段固定，便于探针解析）。
    pub fn liveness() -> RequestResponse<serde_json::Value> {
        RequestResponse::ok(
            "ok",
            serde_json::json!({
                "status": "ok",
                "version": crate::utils::build_info::VERSION,
            }),
        )
    }

    /// 就绪检查：数据库、会话存储、缓存。
    pub async fn readiness(&self) -> (bool, serde_json::Value) {
        let (db_ok, session_ok, cache_ok) = tokio::join!(
            async {
                match self.db.health_check().await {
                    Ok(()) => true,
                    Err(e) => {
                        error!("readyz 数据库检查失败: {}", e);
                        false
                    }
                }
            },
            async { self.sessions.health_check().await },
            async { self.cache.health_check().await },
        );
        let ok = db_ok && session_ok && cache_ok;
        (
            ok,
            serde_json::json!({
                "status": if ok { "ready" } else { "not_ready" },
                "checks": { "database": db_ok, "sessions": session_ok, "cache": cache_ok },
            }),
        )
    }

    pub async fn read_stored_file(&self, object_path: &str) -> anyhow::Result<Vec<u8>> {
        self.storage.read(object_path).await
    }
}
