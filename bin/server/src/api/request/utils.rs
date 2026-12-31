use crate::api::error::RequestError;
use log::{debug, warn};
use uchat_model::{
    event::content::public::{PublicEvent, PublicEventContent},
    frame::FrameCodec,
    message::ServerMessage,
};

use super::Request;

pub(crate) const MAX_USERNAME_CHARS: usize = 64;
pub(crate) const MAX_PASSWORD_BYTES: usize = 128;
pub(crate) const MIN_PASSWORD_LEN: usize = 8;
pub(crate) const MAX_GROUP_NAME_CHARS: usize = 100;
pub(crate) const MAX_GROUP_MEMBERS: usize = 500;
pub(crate) const MAX_AVATAR_BYTES: usize = 2 * 1024 * 1024;
pub(crate) const MAX_MEDIA_BYTES: usize = 25 * 1024 * 1024;
pub(crate) const MAX_ANNOUNCEMENT_CHARS: usize = 500;
pub(crate) const MAX_MENTIONS_PER_MESSAGE: usize = 50;

pub(crate) fn validate_username(username: &str) -> Result<(), &'static str> {
    if username.trim().is_empty() {
        return Err("用户名不能为空");
    }
    if username.chars().count() > MAX_USERNAME_CHARS {
        return Err("用户名长度超出限制");
    }
    if username.chars().any(|c| c.is_control()) {
        return Err("用户名包含非法字符");
    }
    Ok(())
}

pub(crate) fn validate_password(password: &str) -> Result<(), &'static str> {
    if password.len() < MIN_PASSWORD_LEN {
        return Err("密码长度至少为 8 位");
    }
    if password.len() > MAX_PASSWORD_BYTES {
        return Err("密码长度超出限制");
    }
    Ok(())
}

pub(crate) fn validate_message_content(message: &str) -> Result<(), &'static str> {
    if message.trim().is_empty() {
        return Err("消息内容不能为空");
    }
    if message.len() > uchat_model::message::MAX_MESSAGE_BYTES {
        return Err("消息内容超出长度限制");
    }
    Ok(())
}

/// 仅保留当前群成员，去重并限制数量（按出现顺序）。
pub(crate) fn sanitize_mentions(mentions: &[u32], member_ids: &[u32]) -> Vec<u32> {
    let members: std::collections::HashSet<u32> = member_ids.iter().copied().collect();
    let mut seen = std::collections::HashSet::new();
    let mut result = Vec::new();
    for &user_id in mentions {
        if members.contains(&user_id) && seen.insert(user_id) {
            result.push(user_id);
            if result.len() >= MAX_MENTIONS_PER_MESSAGE {
                break;
            }
        }
    }
    result
}

pub(crate) fn validate_announcement(announcement: &str) -> Result<String, &'static str> {
    let trimmed = announcement.trim();
    if trimmed.chars().count() > MAX_ANNOUNCEMENT_CHARS {
        return Err("群公告长度超出限制");
    }
    if trimmed
        .chars()
        .any(|c| c.is_control() && !matches!(c, '\n' | '\r' | '\t'))
    {
        return Err("群公告包含非法字符");
    }
    Ok(trimmed.to_string())
}

pub(crate) fn validate_group_name(name: &str) -> Result<(), &'static str> {
    if name.trim().is_empty() {
        return Err("群名称不能为空");
    }
    if name.chars().count() > MAX_GROUP_NAME_CHARS {
        return Err("群名称长度超出限制");
    }
    if name.chars().any(|c| c.is_control()) {
        return Err("群名称包含非法字符");
    }
    Ok(())
}

impl Request {
    /// 获取群组成员ID列表
    /// 先查cache，如果未命中则查数据库并写入cache
    /// 返回成员ID列表
    pub async fn get_group_member_ids(&self, group_id: u32) -> Result<Vec<u32>, RequestError> {
        // 1. 先查cache
        if let Some(ids) = self.cache.get_group_members(group_id).await {
            debug!("从缓存中获取群组 {} 成员列表: {:?}", group_id, ids);
            Ok(ids)
        } else {
            // 2. cache未命中，查数据库并写入cache
            let groups = self.db.get_group_members(group_id).await?;
            let ids: Vec<u32> = groups.iter().map(|g| g.user_id).collect();
            self.cache.set_group_members(group_id, ids.clone()).await;
            Ok(ids)
        }
    }
    /// 获取用户好友ID列表
    /// 先查cache，如果未命中则查数据库并写入cache
    /// 返回好友ID列表
    pub async fn get_friends_ids(&self, user_id: u32) -> Result<Vec<u32>, RequestError> {
        // 1. 先查cache
        if let Some(ids) = self.cache.get_friends(user_id).await {
            debug!("从缓存中获取用户 {} 好友列表: {:?}", user_id, ids);
            Ok(ids)
        } else {
            // 2. cache未命中，查数据库并写入cache
            let friends = self
                .db
                .get_friends(user_id)
                .await
                .map_err(RequestError::from)?;
            let ids: Vec<u32> = friends.iter().map(|f| f.user_id).collect();
            self.cache.set_friends(user_id, ids.clone()).await;
            Ok(ids)
        }
    }

    /// 仅向指定群成员广播事件。
    pub async fn group_event_broadcast(
        &self,
        group_id: u32,
        event: PublicEvent,
    ) -> Result<(), RequestError> {
        let frame = ServerMessage::Event(event).to_frame()?;
        let ids = self.get_group_member_ids(group_id).await?;
        self.event_bus
            .broadcast_frame(&self.sessions, &ids, frame)
            .await;
        Ok(())
    }

    /// 广播事件（二进制协议帧，支持跨实例）。
    /// - 登录/下线等在线状态事件只发送给好友，避免向群成员泄露在线状态与 IP 前缀；
    /// - 资料更新事件发送给好友与同群成员，便于群聊/通讯录刷新名称与头像。
    pub async fn event_broadcast(
        &self,
        user_id: u32,
        event: PublicEvent,
    ) -> Result<(), RequestError> {
        let include_groups = matches!(&event.event_name, PublicEventContent::UpdateProfile { .. });
        let frame = ServerMessage::Event(event).to_frame()?;
        let mut recipients: std::collections::HashSet<u32> =
            self.get_friends_ids(user_id).await?.into_iter().collect();
        if include_groups {
            match self.db.get_groups(user_id).await {
                Ok(groups) => {
                    for group in groups {
                        match self.get_group_member_ids(group.group_id).await {
                            Ok(ids) => recipients.extend(ids),
                            Err(e) => warn!(
                                "获取群组 {} 成员失败，跳过资料更新广播: {}",
                                group.group_id, e
                            ),
                        }
                    }
                }
                Err(e) => warn!("获取用户 {} 群组失败，资料更新仅广播好友: {}", user_id, e),
            }
        }
        recipients.remove(&user_id);
        let recipients: Vec<u32> = recipients.into_iter().collect();
        self.event_bus
            .broadcast_frame(&self.sessions, &recipients, frame)
            .await;
        Ok(())
    }
}
#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn validates_username_and_password_bounds() {
        assert!(validate_username("alice").is_ok());
        assert!(validate_username(" ").is_err());
        assert!(validate_username(&"a".repeat(MAX_USERNAME_CHARS + 1)).is_err());
        assert!(validate_password("12345678").is_ok());
        assert!(validate_password("short").is_err());
        assert!(validate_password(&"a".repeat(MAX_PASSWORD_BYTES + 1)).is_err());
    }

    #[test]
    fn sanitizes_mentions_to_members_only() {
        let members = [1, 2, 3];
        assert_eq!(sanitize_mentions(&[3, 9, 1, 3, 2], &members), vec![3, 1, 2]);
        assert!(sanitize_mentions(&[], &members).is_empty());
        let many: Vec<u32> = (0..100).collect();
        let members: Vec<u32> = (0..100).collect();
        assert_eq!(
            sanitize_mentions(&many, &members).len(),
            MAX_MENTIONS_PER_MESSAGE
        );
    }

    #[test]
    fn validates_announcement_text() {
        assert!(validate_announcement("  hello\nworld  ").is_ok());
        assert!(validate_announcement(&"a".repeat(MAX_ANNOUNCEMENT_CHARS + 1)).is_err());
        assert!(validate_announcement("bad\u{0007}").is_err());
    }

    #[test]
    fn validates_message_and_group_limits() {
        assert!(validate_message_content("hello").is_ok());
        assert!(validate_message_content("   ").is_err());
        assert!(
            validate_message_content(&"a".repeat(uchat_model::message::MAX_MESSAGE_BYTES + 1))
                .is_err()
        );
        assert!(validate_group_name("team").is_ok());
        assert!(validate_group_name(" ").is_err());
        assert!(validate_group_name(&"g".repeat(MAX_GROUP_NAME_CHARS + 1)).is_err());
    }
}
