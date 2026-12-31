use super::Request;
use axum::extract::ws::Message;
use uchat_model::{RoleType, UserSessionInfo, request::RequestResponse};

impl Request {
    /// 记录敏感操作审计日志（失败只记录服务端日志，不影响主流程）。
    pub(crate) async fn audit(
        &self,
        actor_id: Option<u32>,
        action: &str,
        target: &str,
        detail: &str,
    ) {
        if let Err(e) = self
            .db
            .log_audit_event(actor_id, action, target, detail)
            .await
        {
            log::warn!("写入审计日志失败 action={}: {}", action, e);
        }
    }

    /// 检查session_id是否存在，返回user_id
    pub async fn check_session(&self, session_id: &str) -> Option<u32> {
        self.sessions.check_session(session_id).await
    }

    /// 检查session_id是否存在，返回role
    pub async fn check_session_role(&self, session_id: &str) -> RequestResponse<RoleType> {
        match self.sessions.check_session_role(session_id).await {
            Some(role) => RequestResponse::ok("获取成功", role),
            None => RequestResponse::unauthorized(),
        }
    }

    /// 登陆session sender
    pub async fn register_session(
        &self,
        user_id: u32,
        session_id: &str,
        sender: tokio::sync::mpsc::UnboundedSender<Message>,
    ) {
        self.sessions
            .register_sender(user_id, session_id, sender)
            .await;
    }

    /// 撤销sender
    pub async fn unregister_session(&self, user_id: u32, session_id: &str) {
        self.sessions.unregister_sender(user_id, session_id).await;
    }

    /// 列出当前用户的所有登录会话（不暴露原始 session_id，仅返回指纹标识）。
    pub async fn list_user_sessions(
        &self,
        user_id: u32,
        current_session_id: &str,
    ) -> RequestResponse<Vec<UserSessionInfo>> {
        let current_key = crate::utils::session_fingerprint(current_session_id);
        let mut list: Vec<UserSessionInfo> = self
            .sessions
            .get_user_sessions(user_id)
            .await
            .into_iter()
            .map(|(session_id, info)| {
                let key = crate::utils::session_fingerprint(&session_id);
                UserSessionInfo {
                    current: key == current_key,
                    session_key: key,
                    created_at: info.created_at_ms(),
                    ip: info.ip.map(|ip| ip.to_string()),
                    device: info.device.clone(),
                }
            })
            .collect();
        list.sort_by(|a, b| {
            b.current
                .cmp(&a.current)
                .then_with(|| b.created_at.cmp(&a.created_at))
        });
        RequestResponse::ok("获取成功", list)
    }

    /// 下线当前用户的指定其他设备会话。
    pub async fn revoke_user_session(
        &self,
        user_id: u32,
        current_session_id: &str,
        session_key: &str,
    ) -> RequestResponse<()> {
        if session_key.trim().is_empty() {
            return RequestResponse::bad_request("会话标识不能为空");
        }
        let current_key = crate::utils::session_fingerprint(current_session_id);
        if current_key == session_key {
            return RequestResponse::bad_request("请使用退出登录下线当前设备");
        }
        for (session_id, _info) in self.sessions.get_user_sessions(user_id).await {
            if crate::utils::session_fingerprint(&session_id) == session_key {
                self.sessions.delete_session(&session_id).await;
                self.audit(
                    Some(user_id),
                    "auth.session_revoke",
                    &format!("session:{session_key}"),
                    "",
                )
                .await;
                return RequestResponse::ok("已下线该设备", ());
            }
        }
        RequestResponse::not_found()
    }
}
