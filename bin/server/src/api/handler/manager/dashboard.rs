use crate::server::AppState;
use axum::{
    Extension,
    response::{Html, IntoResponse, Response},
};
use axum_extra::extract::TypedHeader;
use headers::Cookie;
use log::warn;
use uchat_model::manager::OnlineUserTree;

/// 管理后台只读概览。
///
/// 安全性约束：
/// - 仅管理员会话可访问（未登录 401，非管理员 403）；
/// - 不执行任何写操作（会话管理请使用受保护的管理 API）；
/// - 不在页面中输出原始 session_id。
pub async fn handle_admin_dashboard(
    Extension(state): Extension<AppState>,
    TypedHeader(cookies): TypedHeader<Cookie>,
) -> Response {
    let Some(session_id) = cookies.get("session_id") else {
        return uchat_model::ManagerResponse::<()>::unauthorized().into_response();
    };

    let manager = state.manager.lock().await;
    match manager.check_session_role(session_id).await {
        Some(role) if role.is_admin() => {}
        Some(role) => {
            warn!("管理后台访问被拒绝，权限不足: {:?}", role);
            return uchat_model::ManagerResponse::<()>::forbidden().into_response();
        }
        None => {
            warn!("管理后台访问被拒绝，无效或过期的 session");
            return uchat_model::ManagerResponse::<()>::unauthorized().into_response();
        }
    }

    let response = manager.get_online_user().await;
    if response.status {
        if let Some(tree) = response.data.as_ref() {
            return Html(render_dashboard(tree)).into_response();
        }
    }
    response.into_response()
}

fn render_dashboard(tree: &OnlineUserTree) -> String {
    let mut html = String::from(
        r#"<!DOCTYPE html>
<html lang="zh">
<head>
    <meta charset="UTF-8">
    <title>UChat 管理面板</title>
    <style>
        body { font-family: 'Segoe UI', Tahoma, Geneva, Verdana, sans-serif; background: #f4f6f8; color: #333; padding: 30px; margin: 0; }
        h1 { text-align: center; color: #2c3e50; }
        .container { max-width: 900px; margin: 0 auto; }
        .hint { text-align: center; color: #666; margin-bottom: 24px; }
        .user-card { background: #fff; border-radius: 8px; box-shadow: 0 2px 8px rgba(0,0,0,.1); padding: 20px; margin-bottom: 20px; }
        .user-header { font-size: 18px; font-weight: bold; margin-bottom: 10px; }
        .session { margin-left: 10px; font-size: 14px; color: #555; line-height: 1.6; }
    </style>
</head>
<body>
    <div class="container">
        <h1>UChat 在线用户列表</h1>
        <p class="hint">只读概览；完整管理功能请打开 <a href="/admin/">管理面板</a>，会话管理通过需要管理员鉴权的管理 API 执行。</p>
"#,
    );

    let mut users: Vec<_> = tree.users.iter().collect();
    users.sort_by_key(|(user_id, _)| **user_id);

    for (user_id, sessions) in users {
        html.push_str(&format!(
            r#"<div class="user-card"><div class="user-header">用户 ID: {}</div>"#,
            user_id
        ));
        let mut sorted_sessions: Vec<_> = sessions.iter().collect();
        sorted_sessions.sort_by_key(|s| s.created_at);
        for (index, info) in sorted_sessions.into_iter().enumerate() {
            html.push_str(&format!(
                r#"<div class="session">会话 #{} | IP: {} | 创建时间: {}</div>"#,
                index + 1,
                info.ip.as_deref().unwrap_or("-"),
                info.created_at.format("%Y-%m-%d %H:%M:%S")
            ));
        }
        html.push_str("</div>");
    }

    html.push_str("</div></body></html>");
    html
}

#[cfg(test)]
mod tests {
    use super::render_dashboard;
    use chrono::{TimeZone, Utc};
    use std::collections::HashMap;
    use uchat_model::manager::{OnlineUserTree, UserSessionInfo};

    #[test]
    fn dashboard_hides_session_ids_and_actions() {
        let raw_session_id = "0190f4b6-secret-session-id";
        let tree = OnlineUserTree {
            users: HashMap::from([(
                7,
                vec![UserSessionInfo {
                    session_id: raw_session_id.to_string(),
                    user_id: 7,
                    created_at: Utc.timestamp_opt(0, 0).unwrap(),
                    ip: Some("203.0.113.5".to_string()),
                }],
            )]),
        };

        let html = render_dashboard(&tree);
        assert!(html.contains("用户 ID: 7"));
        assert!(html.contains("会话 #1"));
        assert!(html.contains("203.0.113.5"));
        assert!(!html.contains(raw_session_id));
        assert!(!html.contains("clear_all"));
        assert!(!html.contains("remove_user"));
        assert!(!html.contains("<form"));
    }
}
