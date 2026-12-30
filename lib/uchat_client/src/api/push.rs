use super::ApiClient;
use uchat_model::request::PushTokenRequest;

impl ApiClient {
    /// 注册离线推送设备 token（同一用户可注册多个设备）。
    pub async fn register_push_token(
        &self,
        token: &str,
        platform: Option<&str>,
        provider: Option<&str>,
    ) -> anyhow::Result<()> {
        let body = PushTokenRequest {
            token: token.to_string(),
            platform: platform.map(ToString::to_string),
            provider: provider.map(ToString::to_string),
        };
        let resp = self
            .client
            .post(self.url("/push/token"))
            .json(&body)
            .send()
            .await?;
        self.handle_empty_response(resp).await
    }

    /// 注销离线推送设备 token（例如用户退出登录或关闭推送时）。
    pub async fn unregister_push_token(&self, token: &str) -> anyhow::Result<()> {
        let body = PushTokenRequest {
            token: token.to_string(),
            platform: None,
            provider: None,
        };
        let resp = self
            .client
            .delete(self.url("/push/token"))
            .json(&body)
            .send()
            .await?;
        self.handle_empty_response(resp).await
    }
}
