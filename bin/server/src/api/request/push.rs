use log::error;

use uchat_model::request::RequestResponse;

use super::Request;

impl Request {
    pub async fn register_push_token(
        &self,
        user_id: u32,
        token: &str,
        platform: Option<&str>,
    ) -> RequestResponse<()> {
        let token = token.trim();
        if token.is_empty() || token.len() > 512 {
            return RequestResponse::bad_request("推送 token 长度非法");
        }
        let platform = platform.unwrap_or("unknown").trim();
        let platform = if platform.is_empty() || platform.len() > 32 {
            "unknown"
        } else {
            platform
        };
        match self.db.register_push_token(user_id, token, platform).await {
            Ok(()) => RequestResponse::ok("注册成功", ()),
            Err(e) => {
                error!("注册推送 token 失败: {}", e);
                RequestResponse::err("服务器内部错误")
            }
        }
    }

    pub async fn unregister_push_token(&self, user_id: u32, token: &str) -> RequestResponse<()> {
        let token = token.trim();
        if token.is_empty() || token.len() > 512 {
            return RequestResponse::bad_request("推送 token 长度非法");
        }
        match self.db.delete_push_token(user_id, token).await {
            Ok(()) => RequestResponse::ok("移除成功", ()),
            Err(e) => {
                error!("移除推送 token 失败: {}", e);
                RequestResponse::err("服务器内部错误")
            }
        }
    }
}
