pub mod auth;
pub mod friend;
pub mod group;
pub mod message;
pub mod user;

use std::sync::Arc;

use reqwest::{Client, cookie::Jar};
use uchat_model::request::RequestResponse;
use url::Url;

pub struct ApiClient {
    client: Client,
    base_url: String,
    jar: Arc<Jar>,
}

impl ApiClient {
    pub fn new(server_url: &str) -> anyhow::Result<Self> {
        let jar = Arc::new(Jar::default());
        let client = Client::builder()
            .cookie_provider(jar.clone())
            .cookie_store(true)
            .build()?;
        Ok(Self {
            client,
            base_url: server_url.trim_end_matches('/').to_string(),
            jar,
        })
    }

    pub fn ws_url(&self) -> String {
        let http_url = &self.base_url;
        let ws_url = http_url
            .replace("http://", "ws://")
            .replace("https://", "wss://");
        format!("{}/auth/ws", ws_url)
    }

    pub fn client(&self) -> &Client {
        &self.client
    }

    pub fn base_url(&self) -> &str {
        &self.base_url
    }

    /// 登录成功后写入 Cookie，保证后续 HTTP 请求带上 session_id。
    /// 服务端应同时返回 Set-Cookie；这里作为兼容兜底（防止仅 JSON body 返回 session）。
    pub fn set_session_cookie(&self, session_id: &str) -> anyhow::Result<()> {
        let url = Url::parse(&self.base_url)?;
        self.jar.add_cookie_str(
            &format!("session_id={}; Path=/", session_id),
            &url,
        );
        Ok(())
    }

    pub fn clear_session_cookie(&self) {
        if let Ok(url) = Url::parse(&self.base_url) {
            // 过期 cookie，清空本地 jar 中的 session_id
            self.jar.add_cookie_str(
                "session_id=; Path=/; Max-Age=0",
                &url,
            );
        }
    }

    fn url(&self, path: &str) -> String {
        format!("{}{}", self.base_url, path)
    }

    async fn handle_response<T: serde::de::DeserializeOwned>(
        &self,
        resp: reqwest::Response,
    ) -> anyhow::Result<T> {
        let status = resp.status();
        let text = resp.text().await?;
        if !status.is_success() {
            anyhow::bail!("HTTP {}: {}", status, text);
        }
        let parsed: RequestResponse<T> = serde_json::from_str(&text)?;
        if !parsed.status {
            anyhow::bail!("API error: {}", parsed.message);
        }
        parsed
            .data
            .ok_or_else(|| anyhow::anyhow!("empty response data"))
    }

    async fn handle_empty_response(&self, resp: reqwest::Response) -> anyhow::Result<()> {
        let status = resp.status();
        let text = resp.text().await?;
        if !status.is_success() {
            anyhow::bail!("HTTP {}: {}", status, text);
        }
        let parsed: RequestResponse<serde_json::Value> = serde_json::from_str(&text)?;
        if !parsed.status {
            anyhow::bail!("API error: {}", parsed.message);
        }
        Ok(())
    }
}
