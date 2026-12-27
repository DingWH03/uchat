pub mod content;

use super::model::{EventId, GroupId, Timestamp, UserId};
pub use content::EventContent;
use serde::{Deserialize, Serialize};
use std::sync::OnceLock;
use std::sync::atomic::{AtomicU64, Ordering};
use std::time::{SystemTime, UNIX_EPOCH};

// Snowflake 风格事件 ID（42 位毫秒时间戳 + 10 位节点 + 12 位序列），
// 同一节点单进程内严格递增，跨进程/实例通过随机节点位降低碰撞概率。
const NODE_BITS: u32 = 10;
const SEQ_BITS: u32 = 12;
const NODE_MASK: u64 = (1 << NODE_BITS) - 1;
const SEQ_MASK: u64 = (1 << SEQ_BITS) - 1;
const SHIFT: u32 = NODE_BITS + SEQ_BITS;
static LAST_EVENT_ID: AtomicU64 = AtomicU64::new(0);
static NODE_ID: OnceLock<u64> = OnceLock::new();

// ---------- 精简后的事件结构 ----------

#[derive(Clone, Debug, Serialize, Deserialize, Eq, PartialEq)]
#[serde(rename_all = "snake_case")]
pub enum ActorKind {
    System,
    User,
    Group,
}

#[derive(Clone, Debug, Serialize, Deserialize, Eq, PartialEq)]
#[serde(rename_all = "snake_case")]
pub enum EventKind {
    LoginIn,
    LoginOut,
    UpdateProfile,
    MessageSent,
}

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

fn now_ms() -> u64 {
    SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .map(|d| d.as_millis() as u64)
        .unwrap_or(0)
}

fn node_id() -> u64 {
    *NODE_ID.get_or_init(|| {
        let nanos = SystemTime::now()
            .duration_since(UNIX_EPOCH)
            .map(|d| d.as_nanos() as u64)
            .unwrap_or(0);
        let pid = std::process::id() as u64;
        let local = 0u8;
        let stack_entropy = (&local as *const u8 as usize as u64).rotate_left(17);
        (nanos ^ pid.rotate_left(29) ^ stack_entropy.wrapping_mul(0x9e37_79b9_7f4a_7c15))
            & NODE_MASK
    })
}

impl Event {
    pub fn next_id() -> EventId {
        let node = node_id() & NODE_MASK;
        loop {
            let prev = LAST_EVENT_ID.load(Ordering::Relaxed);
            let prev_ms = prev >> SHIFT;
            let prev_seq = prev & SEQ_MASK;
            let now = now_ms();
            let (ms, seq) = if now > prev_ms {
                (now, 0)
            } else if prev_seq < SEQ_MASK {
                (prev_ms, prev_seq + 1)
            } else {
                (prev_ms + 1, 0)
            };
            let next = (ms << SHIFT) | (node << SEQ_BITS) | seq;
            if LAST_EVENT_ID
                .compare_exchange_weak(prev, next, Ordering::Relaxed, Ordering::Relaxed)
                .is_ok()
            {
                return next;
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn event_ids_are_unique_and_increasing_within_process() {
        let a = Event::next_id();
        let b = Event::next_id();
        let c = Event::next_id();
        assert!(a > 0);
        assert!(b > a);
        assert!(c > b);
    }
}
