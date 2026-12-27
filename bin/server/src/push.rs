use std::sync::Arc;
use std::time::{Duration, SystemTime, UNIX_EPOCH};

use log::{debug, warn};
use reqwest::header::{AUTHORIZATION, CONTENT_TYPE, HeaderValue};
use serde::Serialize;
use uchat_model::MessageType;

use crate::config::model::PushConfig;
use crate::db::DB;

const PUSH_MAX_ATTEMPTS: u32 = 5;

#[derive(Clone)]
pub struct PushService {
    client: Option<Arc<PushClient>>,
}

struct PushClient {
    endpoint: String,
    token: Option<String>,
    client: reqwest::Client,
    db: Arc<dyn DB>,
}

#[derive(Debug, Clone, Serialize, serde::Deserialize)]
pub struct PushPayload {
    pub user_id: u32,
    pub title: String,
    pub body: String,
    pub sender_id: u32,
    pub peer_id: u32,
    pub original_peer_id: u32,
    pub is_group: bool,
    pub message_id: u64,
    pub message_type: MessageType,
    pub timestamp: i64,
    #[serde(default)]
    pub tokens: Vec<String>,
}

fn now_ms() -> i64 {
    SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .map(|d| d.as_millis() as i64)
        .unwrap_or(0)
}

impl PushService {
    pub fn disabled() -> Self {
        Self { client: None }
    }

    pub fn from_config(config: &PushConfig, db: Arc<dyn DB>) -> anyhow::Result<Self> {
        if !config.enabled {
            return Ok(Self::disabled());
        }
        if !config.endpoint.starts_with("http://") && !config.endpoint.starts_with("https://") {
            anyhow::bail!("[push].endpoint 必须是 http(s) URL");
        }
        let client = reqwest::Client::builder()
            .timeout(Duration::from_secs(config.timeout_secs.clamp(1, 60)))
            .build()?;
        Ok(Self {
            client: Some(Arc::new(PushClient {
                endpoint: config.endpoint.clone(),
                token: config.token.clone().filter(|t| !t.is_empty()),
                client,
                db,
            })),
        })
    }

    pub fn is_enabled(&self) -> bool {
        self.client.is_some()
    }

    /// 持久化推送到 push_outbox，由后台 worker 异步投递与重试（失败不影响消息主链路）。
    pub fn notify_offline(&self, recipients: Vec<u32>, template: PushPayload) {
        let Some(client) = self.client.clone() else {
            return;
        };
        if recipients.is_empty() {
            return;
        }
        tokio::spawn(async move {
            for user_id in recipients {
                let mut payload = template.clone();
                payload.user_id = user_id;
                payload.tokens.clear();
                match serde_json::to_string(&payload) {
                    Ok(json) => {
                        if let Err(e) = client.db.enqueue_push(user_id, &json, now_ms()).await {
                            warn!("写入推送队列失败 user_id={}: {}", user_id, e);
                        }
                    }
                    Err(e) => warn!("序列化推送负载失败: {}", e),
                }
            }
        });
    }

    /// 启动后台推送 worker：轮询持久化队列、补充设备 token、指数退避重试。
    pub fn spawn_worker(&self) {
        let Some(client) = self.client.clone() else {
            return;
        };
        tokio::spawn(async move {
            let mut interval = tokio::time::interval(Duration::from_secs(2));
            loop {
                interval.tick().await;
                let now = now_ms();
                let entries = match client.db.list_due_pushes(now, 20).await {
                    Ok(entries) => entries,
                    Err(e) => {
                        warn!("读取推送队列失败: {}", e);
                        continue;
                    }
                };
                for entry in entries {
                    let mut payload: PushPayload = match serde_json::from_str(&entry.payload) {
                        Ok(payload) => payload,
                        Err(e) => {
                            warn!("推送负载解析失败 id={}: {}", entry.id, e);
                            let _ = client.db.delete_push_entry(entry.id).await;
                            continue;
                        }
                    };
                    payload.user_id = entry.user_id;
                    payload.tokens = client
                        .db
                        .list_push_tokens(entry.user_id)
                        .await
                        .unwrap_or_default();
                    let result = post_push(&client, &payload).await;
                    match result {
                        Ok(()) => {
                            debug!("推送成功 id={} user_id={}", entry.id, entry.user_id);
                            let _ = client.db.mark_push_delivered(entry.id).await;
                        }
                        Err(error) => {
                            let attempts = entry.attempts + 1;
                            if attempts >= PUSH_MAX_ATTEMPTS {
                                warn!(
                                    "推送达到最大重试次数 id={} attempts={} error={}",
                                    entry.id, attempts, error
                                );
                                let _ = client.db.delete_push_entry(entry.id).await;
                            } else {
                                let backoff_secs = (5u64 << attempts.min(6)).min(300);
                                let next_attempt_at = now_ms() + (backoff_secs as i64) * 1000;
                                warn!(
                                    "推送失败 id={} attempts={} error={} next_retry_in={}s",
                                    entry.id, attempts, error, backoff_secs
                                );
                                let _ = client
                                    .db
                                    .mark_push_failed(entry.id, attempts, next_attempt_at, &error)
                                    .await;
                            }
                        }
                    }
                }
            }
        });
    }
}

async fn post_push(client: &PushClient, payload: &PushPayload) -> Result<(), String> {
    let body = serde_json::to_string(payload).map_err(|e| e.to_string())?;
    let mut req = client
        .client
        .post(&client.endpoint)
        .header(CONTENT_TYPE, "application/json")
        .body(body);
    if let Some(token) = &client.token {
        let value = HeaderValue::from_str(&format!("Bearer {token}"))
            .map_err(|_| "推送 token 含非法字符".to_string())?;
        req = req.header(AUTHORIZATION, value);
    }
    let resp = req.send().await.map_err(|e| e.to_string())?;
    if resp.status().is_success() {
        Ok(())
    } else {
        Err(format!("status={}", resp.status()))
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn push_payload_serializes_expected_fields() {
        let payload = PushPayload {
            user_id: 7,
            title: "新消息".to_string(),
            body: "hello".to_string(),
            sender_id: 1,
            peer_id: 1,
            original_peer_id: 7,
            is_group: false,
            message_id: 99,
            message_type: MessageType::Text,
            timestamp: 1234,
            tokens: vec!["device-token".to_string()],
        };
        let json = serde_json::to_value(&payload).unwrap();
        assert_eq!(json["user_id"], 7);
        assert_eq!(json["body"], "hello");
        assert_eq!(json["message_type"], "text");
        assert_eq!(json["tokens"][0], "device-token");
    }

    #[test]
    fn disabled_push_service_rejects_nothing() {
        assert!(!PushService::disabled().is_enabled());
    }
}
