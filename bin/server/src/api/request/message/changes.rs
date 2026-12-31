use log::error;
use uchat_model::request::RequestResponse;

use super::super::Request;

impl Request {
    /// 拉取当前用户可见的消息编辑/撤回变更（离线补偿）。
    pub async fn get_message_changes(
        &self,
        user_id: u32,
        since: i64,
        after_id: u64,
        after_group: bool,
        limit: u32,
    ) -> RequestResponse<Vec<uchat_model::MessageChange>> {
        match self
            .db
            .get_message_changes(
                user_id,
                since,
                after_id,
                after_group,
                uchat_model::request::clamp_after_limit(limit),
            )
            .await
        {
            Ok(changes) => RequestResponse::ok("获取成功", changes),
            Err(e) => {
                error!("获取消息变更失败: {}", e);
                RequestResponse::err("服务器内部错误")
            }
        }
    }
}
