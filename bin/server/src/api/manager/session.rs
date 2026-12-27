use log::info;

use std::collections::HashMap;
use uchat_model::{ManagerResponse, RoleType, manager::OnlineUserTree};

use super::Manager;

impl Manager {
    /// 移除一个指定 session
    pub async fn remove_session(&self, session_id: &str) -> ManagerResponse<()> {
        info!(
            "响应manager移除session: {}",
            crate::utils::session_fingerprint(session_id)
        );
        self.sessions.delete_session(session_id).await;
        ManagerResponse::ok("移除成功", ())
    }

    /// 获取 session_id 权限
    pub async fn check_session_role(&self, session_id: &str) -> Option<RoleType> {
        self.sessions.check_session_role(session_id).await
    }

    /// 获取在线用户及其会话信息
    pub async fn get_online_user(&self) -> ManagerResponse<OnlineUserTree> {
        info!("响应 manager 获取在线用户");
        let session_map = self.sessions.get_all_online_users_tree().await;
        let mut users = HashMap::with_capacity(session_map.len());
        for (user_id, sessions) in session_map {
            let mut session_infos = Vec::with_capacity(sessions.len());
            for (session_id, info) in sessions {
                session_infos.push(info.to_pub(session_id));
            }
            users.insert(user_id, session_infos);
        }
        ManagerResponse::ok("获取成功", OnlineUserTree { users })
    }
}
