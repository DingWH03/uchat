pub mod auth;
pub mod friend;
pub mod group;
pub mod message;
pub mod push;
pub mod user;

use std::sync::Arc;

use reqwest::{
    Client,
    cookie::Jar,
    header::{HeaderMap, HeaderName, HeaderValue},
};
use uchat_model::request::RequestResponse;
use url::Url;

#[derive(Clone)]
pub struct ApiClient {
    client: Client,
    base_url: String,
    jar: Arc<Jar>,
}

fn normalize_server_url(raw: &str) -> anyhow::Result<String> {
    let trimmed = raw.trim();
    if trimmed.is_empty() {
        anyhow::bail!("服务器地址不能为空");
    }
    let candidate = if trimmed.contains("://") {
        trimmed.to_string()
    } else {
        let host = trimmed.trim_start_matches('/');
        if host.starts_with("localhost")
            || host.starts_with("127.")
            || host.starts_with("10.")
            || host.starts_with("192.168.")
        {
            format!("http://{host}")
        } else {
            format!("https://{host}")
        }
    };
    let parsed = Url::parse(&candidate).map_err(|e| anyhow::anyhow!("服务器地址格式非法: {e}"))?;
    if !matches!(parsed.scheme(), "http" | "https") {
        anyhow::bail!("服务器地址仅支持 http 或 https");
    }
    if parsed.host_str().is_none() {
        anyhow::bail!("服务器地址缺少主机名");
    }
    Ok(candidate.trim_end_matches('/').to_string())
}

impl ApiClient {
    pub fn new(server_url: &str) -> anyhow::Result<Self> {
        Self::new_with_ca(server_url, &[])
    }

    pub fn new_with_ca(server_url: &str, extra_ca: &[std::path::PathBuf]) -> anyhow::Result<Self> {
        let base_url = normalize_server_url(server_url)?;
        let tls_config = crate::tls::build_client_config(extra_ca, &[b"h2", b"http/1.1"])?;
        let jar = Arc::new(Jar::default());
        let user_agent = format!(
            "Uchat/{} ({})",
            env!("CARGO_PKG_VERSION"),
            std::env::consts::OS
        );
        let mut default_headers = HeaderMap::new();
        default_headers.insert(
            HeaderName::from_static("x-uchat-client-version"),
            HeaderValue::from_static(uchat_model::version::RELEASE_VERSION),
        );
        default_headers.insert(
            HeaderName::from_static("x-uchat-protocol-version"),
            HeaderValue::from_str(&uchat_model::frame::VERSION.to_string())?,
        );
        let client = Client::builder()
            .use_preconfigured_tls(tls_config)
            .cookie_provider(jar.clone())
            .cookie_store(true)
            .user_agent(user_agent)
            .default_headers(default_headers)
            .build()?;
        Ok(Self {
            client,
            base_url,
            jar,
        })
    }

    pub fn ws_url(&self) -> String {
        match Url::parse(&self.base_url) {
            Ok(mut url) => {
                let scheme = match url.scheme() {
                    "https" => "wss",
                    _ => "ws",
                };
                let _ = url.set_scheme(scheme);
                let base = url.as_str().trim_end_matches('/').to_string();
                format!("{base}/auth/ws")
            }
            Err(_) => {
                let ws_url = self
                    .base_url
                    .replace("https://", "wss://")
                    .replace("http://", "ws://");
                format!("{ws_url}/auth/ws")
            }
        }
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
        self.jar
            .add_cookie_str(&format!("session_id={}; Path=/", session_id), &url);
        Ok(())
    }

    pub fn clear_session_cookie(&self) {
        if let Ok(url) = Url::parse(&self.base_url) {
            // 过期 cookie，清空本地 jar 中的 session_id
            self.jar
                .add_cookie_str("session_id=; Path=/; Max-Age=0", &url);
        }
    }

    fn url(&self, path: &str) -> String {
        format!("{}{}", self.base_url, path)
    }

    /// 获取服务端版本与客户端兼容性元数据（公开接口）。
    pub async fn get_version_info(&self) -> anyhow::Result<uchat_model::VersionInfo> {
        let resp = self.client.get(self.url("/meta/version")).send().await?;
        self.handle_response(resp).await
    }

    async fn handle_response<T: serde::de::DeserializeOwned>(
        &self,
        resp: reqwest::Response,
    ) -> anyhow::Result<T> {
        let status = resp.status();
        let text = resp.text().await?;
        if status == reqwest::StatusCode::UPGRADE_REQUIRED
            && let Ok(parsed) =
                serde_json::from_str::<RequestResponse<uchat_model::VersionInfo>>(&text)
        {
            let info = parsed.data;
            let upgrade = info
                .as_ref()
                .map(|v| v.upgrade_url.as_str())
                .filter(|v| !v.is_empty())
                .unwrap_or(uchat_model::version::UPGRADE_URL);
            let min = info
                .as_ref()
                .map(|v| v.min_client_version.as_str())
                .unwrap_or("未知");
            anyhow::bail!(
                "客户端版本不兼容：{}（最低客户端版本 {}，升级地址 {}）",
                parsed.message,
                min,
                upgrade
            );
        }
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

#[cfg(test)]
mod url_normalize_tests {
    use super::normalize_server_url;

    #[test]
    fn normalize_server_url_adds_scheme() {
        assert_eq!(
            normalize_server_url("uchat.example.com/").unwrap(),
            "https://uchat.example.com"
        );
        assert_eq!(
            normalize_server_url("localhost:25597").unwrap(),
            "http://localhost:25597"
        );
        assert_eq!(
            normalize_server_url("https://uchat.example.com///").unwrap(),
            "https://uchat.example.com"
        );
        assert!(normalize_server_url("").is_err());
        assert!(normalize_server_url("ftp://example.com").is_err());
    }
}
