pub mod content;

use serde::{Serialize, Deserialize};
use std::sync::atomic::{AtomicU64, Ordering};
use super::model::{UserId, GroupId, Timestamp, EventId};
pub use content::{EventContent};

static NEXT_EVENT_ID: AtomicU64 = AtomicU64::new(1);

// ---------- 精简后的事件结构 ----------

#[derive(Clone, Debug, Serialize, Deserialize, Eq, PartialEq)]
#[serde(rename_all = "snake_case")]
pub enum ActorKind { System, User, Group }

#[derive(Clone, Debug, Serialize, Deserialize, Eq, PartialEq)]
#[serde(rename_all = "snake_case")]
pub enum EventKind { LoginIn, LoginOut, UpdateProfile, MessageSent }

#[derive(Clone, Debug, Serialize, Deserialize, Eq, PartialEq)]
pub struct Event {
    pub event_id: EventId,
    // 事件编号由进程内单调计数器生成；跨实例唯一性由部署层事件总线负责。
    pub timestamp: Timestamp,
    pub actor_kind: ActorKind,
    pub actor_user_id: Option<UserId>,
    pub actor_group_id: Option<GroupId>,
    pub event_kind: EventKind,

    // 根据不同事件类型，字段可能为空
    pub content: Option<EventContent>,
}

impl Event {
    pub fn next_id() -> EventId {
        NEXT_EVENT_ID.fetch_add(1, Ordering::Relaxed)
    }
}

