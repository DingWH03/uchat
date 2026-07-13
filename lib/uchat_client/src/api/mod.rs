pub mod auth;
pub mod friend;
pub mod group;
pub mod message;
pub mod user;

use reqwest::Client;
use uchat_model::request::RequestResponse;

pub struct ApiClient {
    client: Client,
    base_url: String,
}

impl ApiClient {
    pub fn new(server_url: &str) -> anyhow::Result<Self> {
        let client = Client::builder()
            .cookie_store(true)
            .build()?;
        Ok(Self {
            client,
            base_url: server_url.trim_end_matches('/').to_string(),
        })
    }

    pub fn ws_url(&self) -> String {
        let http_url = &self.base_url;
        let ws_url = http_url
            .replace("http://", "ws://")
            .replace("https://", "wss://");
        format!("{}/auth/ws", ws_url)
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
        parsed.data.ok_or_else(|| anyhow::anyhow!("empty response data"))
    }

    async fn handle_empty_response(
        &self,
        resp: reqwest::Response,
    ) -> anyhow::Result<()> {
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
