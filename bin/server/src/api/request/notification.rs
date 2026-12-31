//! 通知偏好、免打扰与按会话静音。
use log::error;
use uchat_model::{ConversationMuteInfo, NotificationSettings, request::RequestResponse};

use super::Request;

impl Request {
    pub async fn get_notification_settings(
        &self,
        user_id: u32,
    ) -> RequestResponse<NotificationSettings> {
        match self.db.get_notification_settings(user_id).await {
            Ok(settings) => RequestResponse::ok("获取成功", settings),
            Err(e) => {
                error!("获取通知设置失败: {}", e);
                RequestResponse::err("服务器内部错误")
            }
        }
    }

    pub async fn update_notification_settings(
        &self,
        user_id: u32,
        req: &uchat_model::request::UpdateNotificationSettingsRequest,
    ) -> RequestResponse<NotificationSettings> {
        let now = chrono::Utc::now().timestamp_millis();
        let dnd_until = req.dnd_until.filter(|until| *until > now);
        for minute in [req.quiet_start_minute, req.quiet_end_minute]
            .into_iter()
            .flatten()
        {
            if minute >= 1440 {
                return RequestResponse::bad_request("静默时段分钟数非法");
            }
        }
        if req
            .timezone_offset_minutes
            .is_some_and(|v| !(-840..=840).contains(&v))
        {
            return RequestResponse::bad_request("时区偏移非法");
        }
        let current = self
            .db
            .get_notification_settings(user_id)
            .await
            .unwrap_or_default();
        let settings = NotificationSettings {
            push_enabled: req.push_enabled,
            dnd_until,
            notify_private: req.notify_private.unwrap_or(current.notify_private),
            notify_group: req.notify_group.unwrap_or(current.notify_group),
            quiet_start_minute: if req.quiet_start_minute.is_some() {
                req.quiet_start_minute
            } else {
                current.quiet_start_minute
            },
            quiet_end_minute: if req.quiet_end_minute.is_some() {
                req.quiet_end_minute
            } else {
                current.quiet_end_minute
            },
            timezone_offset_minutes: req
                .timezone_offset_minutes
                .unwrap_or(current.timezone_offset_minutes),
        };
        match self
            .db
            .update_notification_settings(user_id, &settings)
            .await
        {
            Ok(settings) => RequestResponse::ok("设置已保存", settings),
            Err(e) => {
                error!("更新通知设置失败: {}", e);
                RequestResponse::err("服务器内部错误")
            }
        }
    }

    pub async fn set_conversation_mute(
        &self,
        user_id: u32,
        peer_id: u32,
        is_group: bool,
        muted: bool,
        muted_until: Option<i64>,
    ) -> RequestResponse<ConversationMuteInfo> {
        if is_group && !self.is_group_member(peer_id, user_id).await {
            return RequestResponse::forbidden();
        }
        if !is_group && peer_id == user_id {
            return RequestResponse::bad_request("不能静音自己");
        }
        let now = chrono::Utc::now().timestamp_millis();
        let muted_until = if muted {
            muted_until.filter(|until| *until > now)
        } else {
            None
        };
        match self
            .db
            .set_conversation_mute(user_id, peer_id, is_group, muted, muted_until)
            .await
        {
            Ok(info) => RequestResponse::ok("设置已保存", info),
            Err(e) => {
                error!("设置会话静音失败: {}", e);
                RequestResponse::err("服务器内部错误")
            }
        }
    }

    pub async fn get_conversation_mute(
        &self,
        user_id: u32,
        peer_id: u32,
        is_group: bool,
    ) -> RequestResponse<ConversationMuteInfo> {
        match self
            .db
            .get_conversation_mute(user_id, peer_id, is_group)
            .await
        {
            Ok(info) => RequestResponse::ok("获取成功", info),
            Err(e) => {
                error!("获取会话静音设置失败: {}", e);
                RequestResponse::err("服务器内部错误")
            }
        }
    }
}
