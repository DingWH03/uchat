use log::error;
use uchat_model::{AuditLogEntry, ManagerResponse};

use super::Manager;

impl Manager {
    pub async fn list_audit_logs(
        &self,
        limit: u32,
        offset: u32,
        action: Option<String>,
    ) -> ManagerResponse<Vec<AuditLogEntry>> {
        match self
            .db
            .list_audit_logs(limit, offset, action.as_deref())
            .await
        {
            Ok(list) => ManagerResponse::ok("获取成功", list),
            Err(e) => {
                error!("查询审计日志失败: {}", e);
                ManagerResponse::err("服务器内部错误")
            }
        }
    }
}
