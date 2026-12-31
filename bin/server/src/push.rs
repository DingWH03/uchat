use std::sync::Arc;
use std::time::{Duration, SystemTime, UNIX_EPOCH};

use log::{debug, warn};
use reqwest::header::{AUTHORIZATION, CONTENT_TYPE, HeaderValue};
use serde::Serialize;
use serde_json::json;
use uchat_model::MessageType;

use crate::config::model::PushConfig;
use crate::db::DB;
use crate::metrics::METRICS;

const PUSH_MAX_ATTEMPTS: u32 = 5;
const PUSH_BATCH_SIZE: u32 = 20;
const PUSH_LEASE_MS: i64 = 120_000;
const JPUSH_DEFAULT_ENDPOINT: &str = "https://api.jpush.cn/v3/push";

#[derive(Clone)]
pub struct PushService {
    client: Option<Arc<PushClient>>,
    provider: String,
}

struct PushClient {
    transport: PushTransport,
    provider: String,
    client: reqwest::Client,
    db: Arc<dyn DB>,
}

enum PushTransport {
    Webhook {
        endpoint: String,
        token: Option<String>,
    },
    JPush {
        endpoint: String,
        authorization: String,
        apns_production: bool,
    },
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
    #[serde(default)]
    pub mentions: Vec<u32>,
}

impl PushPayload {
    fn for_recipient(&self, user_id: u32) -> Self {
        let mut payload = self.clone();
        payload.user_id = user_id;
        payload.tokens.clear();
        if payload.mentions.contains(&user_id) {
            payload.title = format!("[有人@你] {}", self.title);
        }
        payload
    }
}

fn now_ms() -> i64 {
    SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .map(|d| d.as_millis() as i64)
        .unwrap_or(0)
}

fn is_http_url(value: &str) -> bool {
    value.starts_with("http://") || value.starts_with("https://")
}

impl PushTransport {
    fn from_config(config: &PushConfig) -> anyhow::Result<Self> {
        let provider = config.provider.trim().to_ascii_lowercase();
        match provider.as_str() {
            "webhook" => {
                let endpoint = config.endpoint.trim();
                if !is_http_url(endpoint) {
                    anyhow::bail!("[push].endpoint 必须是 http(s) URL");
                }
                Ok(Self::Webhook {
                    endpoint: endpoint.to_string(),
                    token: config.token.clone().filter(|t| !t.is_empty()),
                })
            }
            "jpush" => {
                let app_key = config.jpush_app_key.trim();
                let master_secret = config.jpush_master_secret.trim();
                if app_key.is_empty() || master_secret.is_empty() {
                    anyhow::bail!(
                        "[push] provider=\"jpush\" 需要配置 jpush_app_key 与 jpush_master_secret"
                    );
                }
                let endpoint = if config.endpoint.trim().is_empty() {
                    JPUSH_DEFAULT_ENDPOINT
                } else {
                    config.endpoint.trim()
                };
                if !is_http_url(endpoint) {
                    anyhow::bail!("[push].endpoint 必须是 http(s) URL");
                }
                let credentials = base64_encode(format!("{app_key}:{master_secret}").as_bytes());
                Ok(Self::JPush {
                    endpoint: endpoint.to_string(),
                    authorization: format!("Basic {credentials}"),
                    apns_production: config.apns_production,
                })
            }
            other => anyhow::bail!("[push].provider 不支持 \"{other}\"，可选值为 webhook 或 jpush"),
        }
    }

    fn provider(&self) -> &'static str {
        match self {
            Self::Webhook { .. } => "webhook",
            Self::JPush { .. } => "jpush",
        }
    }

    async fn send(&self, http: &reqwest::Client, payload: &PushPayload) -> Result<(), String> {
        match self {
            Self::Webhook { endpoint, token } => {
                let body = serde_json::to_string(payload).map_err(|e| e.to_string())?;
                let mut req = http
                    .post(endpoint)
                    .header(CONTENT_TYPE, "application/json")
                    .body(body);
                if let Some(token) = token {
                    let value = HeaderValue::from_str(&format!("Bearer {token}"))
                        .map_err(|_| "推送 token 含非法字符".to_string())?;
                    req = req.header(AUTHORIZATION, value);
                }
                check_response(req.send().await.map_err(|e| e.to_string())?).await
            }
            Self::JPush {
                endpoint,
                authorization,
                apns_production,
            } => {
                if payload.tokens.is_empty() {
                    return Err("没有可用的 JPush registration_id".to_string());
                }
                let body = serde_json::to_string(&jpush_notification(payload, *apns_production))
                    .map_err(|e| e.to_string())?;
                let auth = HeaderValue::from_str(authorization)
                    .map_err(|_| "JPush Authorization 头非法".to_string())?;
                let req = http
                    .post(endpoint)
                    .header(CONTENT_TYPE, "application/json")
                    .header(AUTHORIZATION, auth)
                    .body(body);
                check_response(req.send().await.map_err(|e| e.to_string())?).await
            }
        }
    }
}

async fn check_response(resp: reqwest::Response) -> Result<(), String> {
    let status = resp.status();
    if status.is_success() {
        Ok(())
    } else {
        let text = resp.text().await.unwrap_or_default();
        let snippet: String = text.chars().take(200).collect();
        Err(format!("status={status} body={snippet}"))
    }
}

fn jpush_extras(payload: &PushPayload) -> serde_json::Value {
    json!({
        "sender_id": payload.sender_id,
        "peer_id": payload.peer_id,
        "original_peer_id": payload.original_peer_id,
        "is_group": payload.is_group,
        "message_id": payload.message_id,
        "message_type": payload.message_type.to_string(),
        "timestamp": payload.timestamp,
        "mentions": payload.mentions,
    })
}

fn jpush_notification(payload: &PushPayload, apns_production: bool) -> serde_json::Value {
    let extras = jpush_extras(payload);
    json!({
        "platform": "all",
        "audience": {
            "registration_id": payload.tokens,
        },
        "notification": {
            "alert": payload.body,
            "android": {
                "alert": payload.body,
                "title": payload.title,
                "extras": extras.clone(),
            },
            "ios": {
                "alert": {
                    "title": payload.title,
                    "body": payload.body,
                },
                "sound": "default",
                "badge": "+1",
                "extras": extras,
            },
        },
        "options": {
            "apns_production": apns_production,
            "time_to_live": 86400,
        },
    })
}

fn base64_encode(input: &[u8]) -> String {
    const TABLE: &[u8; 64] = b"ABCDEFGHIJKLMNOPQRSTUVWXYZabcdefghijklmnopqrstuvwxyz0123456789+/";
    let mut out = String::with_capacity(input.len().div_ceil(3) * 4);
    for chunk in input.chunks(3) {
        let b0 = chunk[0] as u32;
        let b1 = chunk.get(1).copied().unwrap_or(0) as u32;
        let b2 = chunk.get(2).copied().unwrap_or(0) as u32;
        let triple = (b0 << 16) | (b1 << 8) | b2;
        out.push(TABLE[((triple >> 18) & 0x3f) as usize] as char);
        out.push(TABLE[((triple >> 12) & 0x3f) as usize] as char);
        if chunk.len() > 1 {
            out.push(TABLE[((triple >> 6) & 0x3f) as usize] as char);
        } else {
            out.push('=');
        }
        if chunk.len() > 2 {
            out.push(TABLE[(triple & 0x3f) as usize] as char);
        } else {
            out.push('=');
        }
    }
    out
}

impl PushService {
    pub fn disabled() -> Self {
        Self {
            client: None,
            provider: "webhook".to_string(),
        }
    }

    pub fn from_config(config: &PushConfig, db: Arc<dyn DB>) -> anyhow::Result<Self> {
        if !config.enabled {
            return Ok(Self::disabled());
        }
        let transport = PushTransport::from_config(config)?;
        let provider = transport.provider().to_string();
        let client = reqwest::Client::builder()
            .timeout(Duration::from_secs(config.timeout_secs.clamp(1, 60)))
            .build()?;
        Ok(Self {
            client: Some(Arc::new(PushClient {
                transport,
                provider: provider.clone(),
                client,
                db,
            })),
            provider,
        })
    }

    pub fn is_enabled(&self) -> bool {
        self.client.is_some()
    }

    pub fn provider_name(&self) -> &str {
        &self.provider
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
            let mut enqueued = 0usize;
            let now = now_ms();
            for user_id in recipients {
                let is_mention = template.mentions.contains(&user_id);
                match client
                    .db
                    .is_push_suppressed(
                        user_id,
                        template.peer_id,
                        template.is_group,
                        is_mention,
                        now,
                    )
                    .await
                {
                    Ok(true) => {
                        METRICS.push_suppressed();
                        continue;
                    }
                    Ok(false) => {}
                    Err(e) => warn!("检查推送静音设置失败 user_id={}: {}", user_id, e),
                }
                let payload = template.for_recipient(user_id);
                match serde_json::to_string(&payload) {
                    Ok(json) => {
                        if let Err(e) = client.db.enqueue_push(user_id, &json, now_ms()).await {
                            warn!("写入推送队列失败 user_id={}: {}", user_id, e);
                        } else {
                            enqueued += 1;
                        }
                    }
                    Err(e) => warn!("序列化推送负载失败: {}", e),
                }
            }
            METRICS.push_enqueued(enqueued);
        });
    }

    /// 启动后台推送 worker：轮询持久化队列、补充设备 token、指数退避重试。
    pub fn spawn_worker(&self) {
        let Some(client) = self.client.clone() else {
            return;
        };
        let worker_id = format!(
            "{}:{}:{}",
            std::env::var("HOSTNAME").unwrap_or_else(|_| "uchat".to_string()),
            std::process::id(),
            uuid::Uuid::new_v4()
        );
        tokio::spawn(async move {
            let mut interval = tokio::time::interval(Duration::from_secs(2));
            loop {
                interval.tick().await;
                let now = now_ms();
                if let Ok(pending) = client.db.count_pending_pushes(now).await {
                    METRICS.set_push_outbox_pending(pending);
                }
                let entries = match client
                    .db
                    .claim_due_pushes(&worker_id, now, now + PUSH_LEASE_MS, PUSH_BATCH_SIZE)
                    .await
                {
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
                            let _ = client
                                .db
                                .dead_letter_push(
                                    &entry,
                                    &format!("payload parse failed: {e}"),
                                    now_ms(),
                                )
                                .await;
                            METRICS.push_dead_lettered();
                            continue;
                        }
                    };
                    payload.user_id = entry.user_id;
                    payload.tokens = client
                        .db
                        .list_push_tokens(entry.user_id, &client.provider)
                        .await
                        .unwrap_or_default();
                    if payload.tokens.is_empty() {
                        debug!(
                            "跳过无设备 token 的推送 id={} user_id={} provider={}",
                            entry.id, entry.user_id, client.provider
                        );
                        let _ = client.db.mark_push_delivered(entry.id).await;
                        METRICS.push_skipped();
                        continue;
                    }
                    let result = client.transport.send(&client.client, &payload).await;
                    match result {
                        Ok(()) => {
                            debug!(
                                "推送成功 id={} user_id={} provider={}",
                                entry.id, entry.user_id, client.provider
                            );
                            let _ = client.db.mark_push_delivered(entry.id).await;
                            METRICS.push_delivered();
                        }
                        Err(error) => {
                            METRICS.push_failed();
                            let attempts = entry.attempts + 1;
                            if attempts >= PUSH_MAX_ATTEMPTS {
                                warn!(
                                    "推送达到最大重试次数，转入死信 id={} attempts={} error={}",
                                    entry.id, attempts, error
                                );
                                let mut dead_entry = entry.clone();
                                dead_entry.attempts = attempts;
                                let _ = client
                                    .db
                                    .dead_letter_push(&dead_entry, &error, now_ms())
                                    .await;
                                METRICS.push_dead_lettered();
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

#[cfg(test)]
mod tests {
    use super::*;

    fn sample_payload() -> PushPayload {
        PushPayload {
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
            tokens: vec!["rid-1".to_string(), "rid-2".to_string()],
            mentions: Vec::new(),
        }
    }

    #[test]
    fn push_payload_serializes_expected_fields() {
        let payload = sample_payload();
        let json = serde_json::to_value(&payload).unwrap();
        assert_eq!(json["user_id"], 7);
        assert_eq!(json["body"], "hello");
        assert_eq!(json["message_type"], "text");
        assert_eq!(json["tokens"][0], "rid-1");
    }

    #[test]
    fn disabled_push_service_rejects_nothing() {
        let service = PushService::disabled();
        assert!(!service.is_enabled());
        assert_eq!(service.provider_name(), "webhook");
    }

    #[test]
    fn base64_encodes_basic_auth_credentials() {
        assert_eq!(base64_encode(b"user:pass"), "dXNlcjpwYXNz");
        assert_eq!(base64_encode(b"a"), "YQ==");
        assert_eq!(base64_encode(b"abc"), "YWJj");
    }

    #[test]
    fn jpush_notification_contains_audience_and_notification() {
        let payload = sample_payload();
        let body = jpush_notification(&payload, true);
        assert_eq!(body["platform"], "all");
        assert_eq!(body["audience"]["registration_id"][0], "rid-1");
        assert_eq!(body["audience"]["registration_id"][1], "rid-2");
        assert_eq!(body["notification"]["alert"], "hello");
        assert_eq!(body["notification"]["android"]["title"], "新消息");
        assert_eq!(body["notification"]["android"]["extras"]["message_id"], 99);
        assert_eq!(body["notification"]["ios"]["alert"]["body"], "hello");
        assert_eq!(body["options"]["apns_production"], true);
        assert_eq!(body["options"]["time_to_live"], 86400);
    }

    #[test]
    fn push_transport_validates_provider_configuration() {
        let webhook = PushConfig {
            enabled: true,
            provider: "webhook".to_string(),
            endpoint: "https://example.com/push".to_string(),
            ..Default::default()
        };
        assert_eq!(
            PushTransport::from_config(&webhook).unwrap().provider(),
            "webhook"
        );

        let jpush = PushConfig {
            enabled: true,
            provider: "jpush".to_string(),
            jpush_app_key: "app-key".to_string(),
            jpush_master_secret: "master-secret".to_string(),
            apns_production: true,
            ..Default::default()
        };
        let transport = PushTransport::from_config(&jpush).unwrap();
        assert_eq!(transport.provider(), "jpush");
        assert!(matches!(
            transport,
            PushTransport::JPush {
                ref endpoint,
                ref authorization,
                apns_production: true,
            } if endpoint == JPUSH_DEFAULT_ENDPOINT
                && authorization == "Basic YXBwLWtleTptYXN0ZXItc2VjcmV0"
        ));

        let missing_secret = PushConfig {
            jpush_app_key: "app-key".to_string(),
            jpush_master_secret: String::new(),
            ..jpush
        };
        assert!(PushTransport::from_config(&missing_secret).is_err());

        let unknown = PushConfig {
            provider: "unknown".to_string(),
            ..webhook
        };
        assert!(PushTransport::from_config(&unknown).is_err());
    }
}
