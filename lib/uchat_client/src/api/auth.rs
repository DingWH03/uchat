use super::ApiClient;
use uchat_model::{
    RoleType, UserSessionInfo,
    request::{LoginRequest, SessionRevokeRequest},
};

impl ApiClient {
    pub async fn login(&self, userid: u32, password: &str) -> anyhow::Result<String> {
        let body = LoginRequest {
            userid,
            password: password.to_string(),
        };
        let resp = self
            .client
            .post(self.url("/auth/login"))
            .json(&body)
            .send()
            .await?;
        let session_id: String = self.handle_response(resp).await?;
        // 即使响应已带 Set-Cookie，也显式写入，避免仅 body 返回 session 时后续请求无 Cookie
        self.set_session_cookie(&session_id)?;
        Ok(session_id)
    }

    pub async fn logout(&self) -> anyhow::Result<()> {
        let resp = self.client.post(self.url("/auth/logout")).send().await?;
        let result = self.handle_empty_response(resp).await;
        self.clear_session_cookie();
        result
    }

    pub async fn register(&self, username: &str, password: &str) -> anyhow::Result<u32> {
        let body = uchat_model::request::RegisterRequest {
            username: username.to_string(),
            password: password.to_string(),
        };
        let resp = self
            .client
            .post(self.url("/auth/register"))
            .json(&body)
            .send()
            .await?;
        let user_id: u32 = self.handle_response(resp).await?;
        Ok(user_id)
    }

    pub async fn check_session(&self) -> anyhow::Result<RoleType> {
        let resp = self
            .client
            .get(self.url("/auth/check_session"))
            .send()
            .await?;
        let role: RoleType = self.handle_response(resp).await?;
        Ok(role)
    }

    pub async fn change_password(
        &self,
        user_id: u32,
        old_password: &str,
        new_password: &str,
    ) -> anyhow::Result<()> {
        let body = uchat_model::request::PasswordRequest {
            user_id,
            old_password: old_password.to_string(),
            new_password: new_password.to_string(),
        };
        let resp = self
            .client
            .post(self.url("/auth/password"))
            .json(&body)
            .send()
            .await?;
        self.handle_empty_response(resp).await
    }

    /// 校验当前 Cookie 中的会话是否有效。
    /// 返回 Ok(None) 表示会话已失效（401/403）；网络/服务端错误返回 Err。
    pub async fn validate_session(&self) -> anyhow::Result<Option<RoleType>> {
        let resp = self
            .client
            .get(self.url("/auth/check_session"))
            .send()
            .await?;
        if matches!(
            resp.status(),
            reqwest::StatusCode::UNAUTHORIZED | reqwest::StatusCode::FORBIDDEN
        ) {
            return Ok(None);
        }
        let role: RoleType = self.handle_response(resp).await?;
        Ok(Some(role))
    }

    pub async fn list_sessions(&self) -> anyhow::Result<Vec<UserSessionInfo>> {
        let resp = self.client.get(self.url("/auth/sessions")).send().await?;
        self.handle_response(resp).await
    }

    pub async fn revoke_session(&self, session_key: &str) -> anyhow::Result<()> {
        let body = SessionRevokeRequest {
            session_key: session_key.to_string(),
        };
        let resp = self
            .client
            .post(self.url("/auth/sessions/revoke"))
            .json(&body)
            .send()
            .await?;
        self.handle_empty_response(resp).await
    }
}
