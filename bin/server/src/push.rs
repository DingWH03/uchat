use std::sync::Arc;
use std::time::Duration;

use log::{debug, warn};
use reqwest::header::{AUTHORIZATION, CONTENT_TYPE, HeaderValue};
use serde::Serialize;
use uchat_model::MessageType;

use crate::config::model::PushConfig;

#[derive(Clone)]
pub struct PushService {
    client: Option<Arc<PushClient>>,
}

struct PushClient {
    endpoint: String,
    token: Option<String>,
    client: reqwest::Client,
}

#[derive(Debug, Clone, Serialize)]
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
}

impl PushService {
    pub fn disabled() -> Self {
        Self { client: None }
    }

    pub fn from_config(config: &PushConfig) -> anyhow::Result<Self> {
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
            })),
        })
    }

    pub fn is_enabled(&self) -> bool {
        self.client.is_some()
    }

    /// 向离线接收者异步投递推送通知（失败仅记录日志，不阻塞消息主链路）。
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
                let mut req = client
                    .client
                    .post(&client.endpoint)
                    .header(CONTENT_TYPE, "application/json")
                    .json(&payload);
                if let Some(token) = &client.token {
                    match HeaderValue::from_str(&format!("Bearer {token}")) {
                        Ok(value) => {
                            req = req.header(AUTHORIZATION, value);
                        }
                        Err(_) => warn!("推送 token 含非法字符，已跳过鉴权头"),
                    }
                }
                match req.send().await {
                    Ok(resp) if resp.status().is_success() => {
                        debug!("推送成功 user_id={} status={}", user_id, resp.status());
                    }
                    Ok(resp) => {
                        warn!("推送失败 user_id={} status={}", user_id, resp.status());
                    }
                    Err(e) => warn!("推送请求失败 user_id={}: {}", user_id, e),
                }
            }
        });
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
        };
        let json = serde_json::to_value(&payload).unwrap();
        assert_eq!(json["user_id"], 7);
        assert_eq!(json["body"], "hello");
        assert_eq!(json["message_type"], "text");
    }

    #[test]
    fn disabled_push_service_rejects_nothing() {
        assert!(!PushService::disabled().is_enabled());
        let cfg = PushConfig::default();
        assert!(!PushService::from_config(&cfg).unwrap().is_enabled());
        let bad = PushConfig {
            enabled: true,
            endpoint: "ftp://bad".to_string(),
            token: None,
            timeout_secs: 5,
        };
        assert!(PushService::from_config(&bad).is_err());
    }
}
