use log::{error, warn};
use uchat_model::{
    GroupDetailedInfo, GroupFileInfo, GroupJoinRequestInfo, GroupMemberInfo, GroupSimpleInfo,
    UserSimpleInfo, request::RequestResponse,
};

use super::Request;
use super::utils::{MAX_GROUP_MEMBERS, validate_announcement, validate_group_name};

impl Request {
    /// 判断用户是否为群成员（经由缓存查询，群成员变更时缓存失效）。
    pub(crate) async fn is_group_member(&self, group_id: u32, user_id: u32) -> bool {
        match self.get_group_member_ids(group_id).await {
            Ok(ids) => ids.contains(&user_id),
            Err(e) => {
                error!("检查群组 {} 成员关系失败: {}", group_id, e);
                false
            }
        }
    }

    /// 创建一个新的群聊，在创建时附带群成员列表
    pub async fn create_group(
        &self,
        user_id: u32,
        group_name: &str,
        mut members: Vec<u32>,
    ) -> RequestResponse<u32> {
        if let Err(message) = validate_group_name(group_name) {
            return RequestResponse::bad_request(message);
        }
        members.retain(|&id| id != user_id);
        members.sort_unstable();
        members.dedup();
        if members.len() > MAX_GROUP_MEMBERS {
            return RequestResponse::bad_request("群成员数量超出限制");
        }
        match self
            .db
            .create_group(user_id, group_name.trim(), members)
            .await
        {
            Ok(id) => {
                self.cache.invalidate_group_members(id).await;
                RequestResponse::ok("创建成功", id)
            }
            Err(e) => {
                error!("创建群组失败: {}", e);
                RequestResponse::err("服务器内部错误")
            }
        }
    }
    /// 用户提交加入群聊申请（需群主/管理员审批）。
    pub async fn join_group(&self, user_id: u32, group_id: u32) -> RequestResponse<()> {
        match self.db.get_groupinfo(group_id).await {
            Ok(Some(_)) => {}
            Ok(None) => return RequestResponse::not_found(),
            Err(e) => {
                error!("查询群聊 {} 失败: {}", group_id, e);
                return RequestResponse::err("服务器内部错误");
            }
        }
        match self.db.get_group_member_role(group_id, user_id).await {
            Ok(Some(_)) => return RequestResponse::bad_request("你已在群聊中"),
            Ok(None) => {}
            Err(e) => {
                error!("查询群成员关系失败: {}", e);
                return RequestResponse::err("服务器内部错误");
            }
        }
        match self.db.create_group_join_request(group_id, user_id).await {
            Ok(()) => RequestResponse::ok("申请已提交，等待管理员审批", ()),
            Err(e) => {
                error!("提交加入群聊申请失败：{}", e);
                RequestResponse::err("服务器内部错误")
            }
        }
    }

    async fn ensure_group_admin_or_owner(
        &self,
        group_id: u32,
        user_id: u32,
    ) -> RequestResponse<()> {
        match self.db.get_group_member_role(group_id, user_id).await {
            Ok(Some(role)) if role == "owner" || role == "admin" => RequestResponse::ok("", ()),
            Ok(_) => RequestResponse::forbidden(),
            Err(e) => {
                error!("查询群成员角色失败: {}", e);
                RequestResponse::err("服务器内部错误")
            }
        }
    }

    /// 待审批的入群申请列表（仅群主/管理员）。
    pub async fn get_group_join_requests(
        &self,
        user_id: u32,
        group_id: u32,
    ) -> RequestResponse<Vec<GroupJoinRequestInfo>> {
        let check = self.ensure_group_admin_or_owner(group_id, user_id).await;
        if !check.status {
            return RequestResponse::forbidden();
        }
        match self.db.get_group_join_requests(group_id).await {
            Ok(list) => RequestResponse::ok("获取成功", list),
            Err(e) => {
                error!("获取群加入申请失败: {}", e);
                RequestResponse::err("服务器内部错误")
            }
        }
    }

    /// 审批入群申请（仅群主/管理员）。
    pub async fn review_group_join_request(
        &self,
        user_id: u32,
        group_id: u32,
        target_user_id: u32,
        approve: bool,
    ) -> RequestResponse<()> {
        let check = self.ensure_group_admin_or_owner(group_id, user_id).await;
        if !check.status {
            return RequestResponse::forbidden();
        }
        match self
            .db
            .review_group_join_request(group_id, target_user_id, approve)
            .await
        {
            Ok(()) => {
                if approve {
                    self.cache.invalidate_group_members(group_id).await;
                }
                RequestResponse::ok(
                    if approve {
                        "已同意加入申请"
                    } else {
                        "已拒绝加入申请"
                    },
                    (),
                )
            }
            Err(crate::db::error::DBError::NotFound) => RequestResponse::not_found(),
            Err(e) => {
                error!("审批群加入申请失败: {}", e);
                RequestResponse::err("服务器内部错误")
            }
        }
    }
    /// 用户退出群聊；群主退出时自动把群主转让给最早加入的其他成员。
    pub async fn leave_group(&self, user_id: u32, group_id: u32) -> RequestResponse<()> {
        if !self.is_group_member(group_id, user_id).await {
            return RequestResponse::bad_request("你不在该群聊中");
        }
        if let Ok(Some(role)) = self.db.get_group_member_role(group_id, user_id).await
            && role == "owner"
            && let Ok(members) = self.db.get_group_members_with_roles(group_id).await
            && let Some(next) = members
                .into_iter()
                .find(|m| m.user_id != user_id && m.role != "owner")
            && let Err(e) = self
                .db
                .set_group_member_role(group_id, next.user_id, "owner")
                .await
        {
            error!("转让群主失败: {}", e);
            return RequestResponse::err("服务器内部错误");
        }
        match self.db.leave_group(user_id, group_id).await {
            Ok(_) => {
                self.cache.invalidate_group_members(group_id).await;
                RequestResponse::ok("退出成功", ())
            }
            Err(e) => {
                error!("退出群聊失败：{}", e);
                RequestResponse::bad_request("群聊不存在或服务器错误")
            }
        }
    }

    /// 修改群公告（仅群主/管理员）。
    pub async fn update_group_announcement(
        &self,
        user_id: u32,
        group_id: u32,
        announcement: &str,
    ) -> RequestResponse<()> {
        let announcement = match validate_announcement(announcement) {
            Ok(text) => text,
            Err(message) => return RequestResponse::bad_request(message),
        };
        let check = self.ensure_group_admin_or_owner(group_id, user_id).await;
        if !check.status {
            return RequestResponse::forbidden();
        }
        match self
            .db
            .update_group_announcement(group_id, &announcement)
            .await
        {
            Ok(()) => {
                let ev = uchat_model::event::Event {
                    event_id: uchat_model::event::Event::next_id(),
                    timestamp: chrono::Utc::now().timestamp_millis(),
                    actor_kind: uchat_model::event::ActorKind::Group,
                    actor_user_id: Some(user_id),
                    actor_group_id: Some(group_id),
                    event_kind: uchat_model::event::EventKind::UpdateProfile,
                    content: Some(uchat_model::event::EventContent::UpdateProfile(
                        uchat_model::event::content::private::ProfileInfo {
                            user_id: None,
                            group_id: Some(group_id),
                        },
                    )),
                };
                if let Err(e) = self.group_event_broadcast(group_id, ev.to_public()).await {
                    error!("广播群 {} 公告更新事件失败: {}", group_id, e);
                }
                RequestResponse::ok("修改成功", ())
            }
            Err(crate::db::error::DBError::NotFound) => RequestResponse::not_found(),
            Err(e) => {
                error!("修改群公告失败: {}", e);
                RequestResponse::err("服务器内部错误")
            }
        }
    }

    /// 群成员及角色列表（仅成员可见）
    pub async fn get_group_members_detailed(
        &self,
        user_id: u32,
        group_id: u32,
    ) -> RequestResponse<Vec<GroupMemberInfo>> {
        if !self.is_group_member(group_id, user_id).await {
            return RequestResponse::forbidden();
        }
        match self.db.get_group_members_with_roles(group_id).await {
            Ok(list) => RequestResponse::ok("获取成功", list),
            Err(e) => {
                error!("获取群成员角色失败: {}", e);
                RequestResponse::err("服务器内部错误")
            }
        }
    }

    /// 修改群名称（仅群主/管理员）
    pub async fn update_group_name(
        &self,
        user_id: u32,
        group_id: u32,
        title: &str,
    ) -> RequestResponse<()> {
        if let Err(message) = validate_group_name(title) {
            return RequestResponse::bad_request(message);
        }
        match self.db.get_group_member_role(group_id, user_id).await {
            Ok(Some(role)) if role == "owner" || role == "admin" => {}
            Ok(_) => return RequestResponse::forbidden(),
            Err(e) => {
                error!("查询群成员角色失败: {}", e);
                return RequestResponse::err("服务器内部错误");
            }
        }
        match self.db.update_group_name(group_id, title.trim()).await {
            Ok(()) => {
                let ev = uchat_model::event::Event {
                    event_id: uchat_model::event::Event::next_id(),
                    timestamp: chrono::Utc::now().timestamp_millis(),
                    actor_kind: uchat_model::event::ActorKind::Group,
                    actor_user_id: Some(user_id),
                    actor_group_id: Some(group_id),
                    event_kind: uchat_model::event::EventKind::UpdateProfile,
                    content: Some(uchat_model::event::EventContent::UpdateProfile(
                        uchat_model::event::content::private::ProfileInfo {
                            user_id: None,
                            group_id: Some(group_id),
                        },
                    )),
                };
                if let Err(e) = self.group_event_broadcast(group_id, ev.to_public()).await {
                    error!("广播群 {} 资料更新事件失败: {}", group_id, e);
                }
                RequestResponse::ok("修改成功", ())
            }
            Err(crate::db::error::DBError::NotFound) => RequestResponse::not_found(),
            Err(e) => {
                error!("修改群名称失败: {}", e);
                RequestResponse::err("服务器内部错误")
            }
        }
    }

    /// 移除群成员（仅群主/管理员，不能移除群主）
    pub async fn remove_group_member(
        &self,
        user_id: u32,
        group_id: u32,
        target_id: u32,
    ) -> RequestResponse<()> {
        match self.db.get_group_member_role(group_id, user_id).await {
            Ok(Some(role)) if role == "owner" || role == "admin" => {}
            Ok(_) => return RequestResponse::forbidden(),
            Err(e) => {
                error!("查询群成员角色失败: {}", e);
                return RequestResponse::err("服务器内部错误");
            }
        }
        match self.db.get_group_member_role(group_id, target_id).await {
            Ok(None) => return RequestResponse::not_found(),
            Ok(Some(role)) if role == "owner" => {
                return RequestResponse::bad_request("不能移除群主");
            }
            Ok(Some(target_role)) if target_role == "admin" => {
                let requester_role = self
                    .db
                    .get_group_member_role(group_id, user_id)
                    .await
                    .ok()
                    .flatten();
                if requester_role.as_deref() != Some("owner") {
                    return RequestResponse::forbidden();
                }
            }
            Ok(Some(_)) => {}
            Err(e) => {
                error!("查询目标成员角色失败: {}", e);
                return RequestResponse::err("服务器内部错误");
            }
        }
        match self.db.remove_group_member(group_id, target_id).await {
            Ok(()) => {
                self.cache.invalidate_group_members(group_id).await;
                RequestResponse::ok("已移出群聊", ())
            }
            Err(e) => {
                error!("移除群成员失败: {}", e);
                RequestResponse::err("服务器内部错误")
            }
        }
    }

    /// 设置群管理员/成员角色（仅群主）
    pub async fn set_group_role(
        &self,
        user_id: u32,
        group_id: u32,
        target_id: u32,
        role: &str,
    ) -> RequestResponse<()> {
        if !matches!(role, "admin" | "member") {
            return RequestResponse::bad_request("不支持的角色");
        }
        match self.db.get_group_member_role(group_id, user_id).await {
            Ok(Some(role)) if role == "owner" => {}
            Ok(_) => return RequestResponse::forbidden(),
            Err(e) => {
                error!("查询群主角色失败: {}", e);
                return RequestResponse::err("服务器内部错误");
            }
        }
        if user_id == target_id {
            return RequestResponse::bad_request("不能修改自己的群主角色");
        }
        match self.db.get_group_member_role(group_id, target_id).await {
            Ok(None) => return RequestResponse::not_found(),
            Ok(Some(role)) if role == "owner" => {
                return RequestResponse::bad_request("不能修改群主角色");
            }
            Ok(Some(_)) => {}
            Err(e) => {
                error!("查询目标成员角色失败: {}", e);
                return RequestResponse::err("服务器内部错误");
            }
        }
        match self
            .db
            .set_group_member_role(group_id, target_id, role)
            .await
        {
            Ok(()) => RequestResponse::ok("设置成功", ()),
            Err(e) => {
                error!("设置群成员角色失败: {}", e);
                RequestResponse::err("服务器内部错误")
            }
        }
    }
    /// 获取一个用户的所有群聊
    pub async fn get_groups(&self, id: u32) -> RequestResponse<Vec<GroupSimpleInfo>> {
        match self.db.get_groups(id).await {
            Ok(list) => RequestResponse::ok("获取成功", list),
            Err(e) => {
                error!("数据库获取群聊列表失败: {}", e);
                RequestResponse::err("服务器内部错误")
            }
        }
    }
    /// 获取某个群聊的群聊成员（仅群成员可见）
    pub async fn get_group_members(
        &self,
        user_id: u32,
        group_id: u32,
    ) -> RequestResponse<Vec<UserSimpleInfo>> {
        if !self.is_group_member(group_id, user_id).await {
            return RequestResponse::forbidden();
        }
        match self.db.get_group_members(group_id).await {
            Ok(list) => RequestResponse::ok("获取成功", list),
            Err(e) => {
                error!("数据库获取群聊成员失败: {}", e);
                RequestResponse::err("服务器内部错误")
            }
        }
    }
    /// 返回群组的详细信息（仅群成员可见）
    pub async fn get_groupinfo(&self, user_id: u32, id: u32) -> RequestResponse<GroupDetailedInfo> {
        let is_member = self.is_group_member(id, user_id).await;
        match self.db.get_groupinfo(id).await {
            Ok(Some(mut info)) => {
                // 非群成员仅可查看群名称、群号和人数，用于加群前的预览；
                // 群公告与禁言策略只对群成员可见。
                if !is_member {
                    info.announcement.clear();
                    info.mute_all = false;
                }
                RequestResponse::ok("获取成功", info)
            }
            Ok(None) => {
                warn!("数据库中无群组: {}的信息", id);
                RequestResponse::not_found()
            }
            Err(e) => {
                error!("获取群组的详细信息失败，检查数据库错误: {}", e);
                RequestResponse::err("服务器内部错误")
            }
        }
    }

    /// 检查群内是否允许该用户发送消息（禁言/全员禁言，管理员与群主豁免）。
    pub(crate) async fn group_send_denied_reason(
        &self,
        group_id: u32,
        user_id: u32,
    ) -> Option<&'static str> {
        match self.db.get_group_member_role(group_id, user_id).await {
            Ok(Some(role)) if role == "owner" || role == "admin" => return None,
            Ok(Some(_)) => {}
            Ok(None) => return Some("不是群成员"),
            Err(e) => {
                error!("查询群成员角色失败: {}", e);
                return Some("服务器内部错误");
            }
        }
        if let Ok(Some(info)) = self.db.get_groupinfo(group_id).await
            && info.mute_all
        {
            return Some("群聊已开启全员禁言");
        }
        match self.db.get_group_member_mute(group_id, user_id).await {
            Ok(Some(Some(until))) if until > chrono::Utc::now().timestamp_millis() => {
                Some("你已被禁言")
            }
            Ok(_) => None,
            Err(e) => {
                error!("查询群成员禁言状态失败: {}", e);
                Some("服务器内部错误")
            }
        }
    }

    /// 在群内设置成员禁言（群主/管理员）。
    pub async fn set_group_member_mute(
        &self,
        requester_id: u32,
        group_id: u32,
        target_id: u32,
        mute_seconds: Option<u64>,
    ) -> RequestResponse<()> {
        let requester_role = match self.db.get_group_member_role(group_id, requester_id).await {
            Ok(Some(role)) => role,
            Ok(None) => return RequestResponse::forbidden(),
            Err(e) => {
                error!("查询群成员角色失败: {}", e);
                return RequestResponse::err("服务器内部错误");
            }
        };
        if requester_role != "owner" && requester_role != "admin" {
            return RequestResponse::forbidden();
        }
        let target_role = match self.db.get_group_member_role(group_id, target_id).await {
            Ok(Some(role)) => role,
            Ok(None) => return RequestResponse::not_found(),
            Err(e) => {
                error!("查询目标群成员角色失败: {}", e);
                return RequestResponse::err("服务器内部错误");
            }
        };
        if target_role == "owner" {
            return RequestResponse::bad_request("不能禁言群主");
        }
        if requester_role == "admin" && target_role == "admin" {
            return RequestResponse::forbidden();
        }
        let muted_until = match mute_seconds {
            Some(secs) if secs > 0 => {
                let secs = secs.min(365 * 24 * 3600);
                Some(chrono::Utc::now().timestamp_millis() + (secs as i64) * 1000)
            }
            _ => None,
        };
        match self
            .db
            .set_group_member_mute(group_id, target_id, muted_until)
            .await
        {
            Ok(()) => {
                self.audit(
                    Some(requester_id),
                    if muted_until.is_some() {
                        "group.member_mute"
                    } else {
                        "group.member_unmute"
                    },
                    &format!("group:{group_id} user:{target_id}"),
                    &format!("muted_until={muted_until:?}"),
                )
                .await;
                RequestResponse::ok("设置成功", ())
            }
            Err(e) => {
                error!("设置群成员禁言失败: {}", e);
                RequestResponse::err("服务器内部错误")
            }
        }
    }

    /// 设置群全员禁言（群主/管理员）。
    pub async fn set_group_mute_all(
        &self,
        requester_id: u32,
        group_id: u32,
        muted: bool,
    ) -> RequestResponse<()> {
        let check = self
            .ensure_group_admin_or_owner(group_id, requester_id)
            .await;
        if !check.status {
            return RequestResponse::forbidden();
        }
        match self.db.set_group_mute_all(group_id, muted).await {
            Ok(()) => {
                self.audit(
                    Some(requester_id),
                    if muted {
                        "group.mute_all_on"
                    } else {
                        "group.mute_all_off"
                    },
                    &format!("group:{group_id}"),
                    "",
                )
                .await;
                RequestResponse::ok("设置成功", ())
            }
            Err(crate::db::error::DBError::NotFound) => RequestResponse::not_found(),
            Err(e) => {
                error!("设置全员禁言失败: {}", e);
                RequestResponse::err("服务器内部错误")
            }
        }
    }

    /// 群文件/媒体列表（仅群成员可见）。
    pub async fn get_group_files(
        &self,
        user_id: u32,
        group_id: u32,
        before_ts: Option<i64>,
        before_id: Option<u64>,
        limit: u32,
    ) -> RequestResponse<Vec<GroupFileInfo>> {
        if !self.is_group_member(group_id, user_id).await {
            return RequestResponse::forbidden();
        }
        match self
            .db
            .get_group_files(group_id, before_ts, before_id, limit.clamp(1, 100))
            .await
        {
            Ok(list) => RequestResponse::ok("获取成功", list),
            Err(e) => {
                error!("获取群文件列表失败: {}", e);
                RequestResponse::err("服务器内部错误")
            }
        }
    }

    /// 删除群文件/媒体消息：发送者本人或群主/管理员可删除（标记撤回并从群文件列表隐藏）。
    pub async fn delete_group_file(
        &self,
        user_id: u32,
        group_id: u32,
        message_id: u64,
    ) -> RequestResponse<()> {
        let role = match self.db.get_group_member_role(group_id, user_id).await {
            Ok(Some(role)) => role,
            Ok(None) => return RequestResponse::forbidden(),
            Err(e) => {
                error!("检查群成员角色失败: {}", e);
                return RequestResponse::err("服务器内部错误");
            }
        };
        let meta = match self.db.get_message_meta(message_id, true).await {
            Ok(Some(meta)) if meta.peer_id == group_id => meta,
            Ok(_) => return RequestResponse::not_found(),
            Err(e) => {
                error!("读取群消息元信息失败: {}", e);
                return RequestResponse::err("服务器内部错误");
            }
        };
        let is_manager = role == "owner" || role == "admin";
        if meta.sender_id != user_id && !is_manager {
            return RequestResponse::forbidden();
        }
        match self
            .db
            .update_message_content(
                message_id,
                true,
                uchat_model::message::RECALLED_MESSAGE_TEXT,
                true,
            )
            .await
        {
            Ok(_) => RequestResponse::ok("删除成功", ()),
            Err(e) => {
                error!("删除群文件消息失败: {}", e);
                RequestResponse::err("服务器内部错误")
            }
        }
    }
}
