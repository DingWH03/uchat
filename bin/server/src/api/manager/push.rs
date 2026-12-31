use log::{error, info};
use uchat_model::{ManagerResponse, PushDeadLetterInfo};

use super::Manager;

impl Manager {
    pub async fn list_push_dead_letters(
        &self,
        limit: u32,
        offset: u32,
    ) -> ManagerResponse<Vec<PushDeadLetterInfo>> {
        match self.db.list_dead_letter_pushes(limit, offset).await {
            Ok(list) => ManagerResponse::ok("获取成功", list),
            Err(e) => {
                error!("获取推送死信列表失败: {}", e);
                ManagerResponse::err("服务器内部错误")
            }
        }
    }

    pub async fn retry_push_dead_letter(&self, id: u64) -> ManagerResponse<u64> {
        info!("管理员重试推送死信: {}", id);
        let now = chrono::Utc::now().timestamp_millis();
        match self.db.retry_dead_letter_push(id, now).await {
            Ok(true) => ManagerResponse::ok("重新入队成功", id),
            Ok(false) => ManagerResponse {
                status: false,
                code: 404,
                message: "死信不存在".to_string(),
                data: None,
            },
            Err(e) => {
                error!("重试推送死信失败: {}", e);
                ManagerResponse::err("服务器内部错误")
            }
        }
    }

    pub async fn delete_push_dead_letter(&self, id: u64) -> ManagerResponse<u64> {
        info!("管理员删除推送死信: {}", id);
        match self.db.delete_dead_letter_push(id).await {
            Ok(true) => ManagerResponse::ok("删除成功", id),
            Ok(false) => ManagerResponse {
                status: false,
                code: 404,
                message: "死信不存在".to_string(),
                data: None,
            },
            Err(e) => {
                error!("删除推送死信失败: {}", e);
                ManagerResponse::err("服务器内部错误")
            }
        }
    }
}
