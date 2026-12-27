use uchat_model::{request::RequestResponse, GroupDetailedInfo, GroupSimpleInfo, UserSimpleInfo};
use log::{error, warn};

use super::utils::{
    validate_group_name, MAX_GROUP_MEMBERS,
};
use super::Request;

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
        match self.db.create_group(user_id, group_name.trim(), members).await {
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
    /// 用户申请加入群聊
    pub async fn join_group(&self, user_id: u32, group_id: u32) -> RequestResponse<()> {
        match self.db.join_group(user_id, group_id).await {
            Ok(_) => {
                self.cache.invalidate_group_members(group_id).await;
                RequestResponse::ok("加入成功", ())
            }
            Err(e) => {
                error!("加入群聊失败：{}", e);
                RequestResponse::bad_request("群聊不存在或服务器错误")
            }
        }
    }
    /// 用户退出群聊
    pub async fn leave_group(&self, user_id: u32, group_id: u32) -> RequestResponse<()> {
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
    pub async fn get_groupinfo(
        &self,
        user_id: u32,
        id: u32,
    ) -> RequestResponse<GroupDetailedInfo> {
        if !self.is_group_member(id, user_id).await {
            return RequestResponse::forbidden();
        }
        match self.db.get_groupinfo(id).await {
            Ok(Some(info)) => RequestResponse::ok("获取成功", info),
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
}
