use uchat_model::{request::RequestResponse, UserSimpleInfo, UserSimpleInfoWithStatus, UserStatus};
use log::error;
use crate::api::error::RequestError;

use super::Request;

impl Request {
    /// 获取该用户所有在线好友的信息
    pub async fn get_online_friends(
        &self,
        user_id: u32,
    ) -> Result<Vec<UserSimpleInfo>, RequestError> {
        // 获取所有好友（从数据库）
        let all_friends = self.db.get_friends(user_id).await?;
        // 过滤在线好友（根据 sessions 判断）
        let mut online_friends = Vec::new();
        for friend in all_friends {
            let sessions = self.sessions.get_sessions_by_user(friend.user_id).await;
            if sessions.is_some_and(|sessions| !sessions.is_empty()) {
                online_friends.push(friend);
            }
        }

        Ok(online_friends)
    }

    /// 返回一个用户的好友列表
    pub async fn get_friends(&self, id: u32) -> RequestResponse<Vec<UserSimpleInfo>> {
        match self.db.get_friends(id).await {
            Ok(list) => RequestResponse::ok("获取成功", list),
            Err(e) => {
                error!("数据库获取好友列表失败: {}", e);
                RequestResponse::err("服务器内部错误")
            }
        }
    }
    /// 返回一个带有在线信息的好友列表
    pub async fn get_friends_with_status(
        &self,
        id: u32,
    ) -> RequestResponse<Vec<UserSimpleInfoWithStatus>> {
        let friends_resp = self.get_friends(id).await;
        if !friends_resp.status {
            return RequestResponse::err(friends_resp.message);
        }

        // 安全地解包数据
        let friends = match friends_resp.data {
            Some(friends) => friends,
            None => return RequestResponse::ok("获取成功", Vec::new()),
        };

        let session_manager = self.sessions.clone();
        let futures = friends.into_iter().map(|friend| {
            let session_manager = session_manager.clone();
            async move {
                let online = session_manager
                    .get_sessions_by_user(friend.user_id)
                    .await
                    .is_some_and(|sessions| !sessions.is_empty());

                UserSimpleInfoWithStatus {
                    base: friend,
                    online,
                }
            }
        });

        let result = futures::future::join_all(futures).await;

        RequestResponse::ok("获取成功", result)
    }

    /// 批量查询用户在线状态，返回 Vec<UserStatus>
    pub async fn get_status_by_userids(
        &self,
        user_ids: &[u32],
    ) -> RequestResponse<Vec<UserStatus>> {
        let session_manager = self.sessions.clone();

        // 生成异步任务，查询每个 user_id 是否在线，返回 UserStatus 结构体
        let futures = user_ids.iter().map(|&user_id| {
            let session_manager = session_manager.clone();
            async move {
                let online = session_manager
                    .get_sessions_by_user(user_id)
                    .await
                    .is_some_and(|sessions| !sessions.is_empty());
                UserStatus { user_id, online }
            }
        });

        let result = futures::future::join_all(futures).await;

        RequestResponse::ok("获取成功", result)
    }
    /// 发送好友申请；若对方已向自己发送申请则直接成为好友。
    pub async fn add_friend(&self, user_id: u32, friend_id: u32) -> RequestResponse<()> {
        if user_id == friend_id {
            return RequestResponse::bad_request("不能添加自己为好友");
        }
        match self.db.get_userinfo(friend_id).await {
            Ok(Some(_)) => {}
            Ok(None) => return RequestResponse::bad_request("该用户不存在"),
            Err(e) => {
                error!("查询目标好友失败: {}", e);
                return RequestResponse::err("服务器内部错误");
            }
        }
        match self.db.are_friends(user_id, friend_id).await {
            Ok(true) => return RequestResponse::bad_request("已经是好友"),
            Ok(false) => {}
            Err(e) => {
                error!("查询好友关系失败: {}", e);
                return RequestResponse::err("服务器内部错误");
            }
        }
        match self.db.has_friend_request(friend_id, user_id).await {
            Ok(true) => {
                // 对方已发送过申请，直接同意
                match self.db.accept_friend_request(user_id, friend_id).await {
                    Ok(()) => {
                        self.cache.invalidate_friends(user_id).await;
                        self.cache.invalidate_friends(friend_id).await;
                        return RequestResponse::ok("已同意好友申请", ());
                    }
                    Err(e) => {
                        error!("自动同意好友申请失败: {}", e);
                        return RequestResponse::err("服务器内部错误");
                    }
                }
            }
            Ok(false) => {}
            Err(e) => {
                error!("查询好友申请失败: {}", e);
                return RequestResponse::err("服务器内部错误");
            }
        }
        match self.db.create_friend_request(user_id, friend_id).await {
            Ok(()) => RequestResponse::ok("好友申请已发送", ()),
            Err(e) => {
                error!("创建好友申请失败: {}", e);
                RequestResponse::err("服务器内部错误")
            }
        }
    }

    pub async fn get_friend_requests(&self, user_id: u32) -> RequestResponse<Vec<uchat_model::FriendRequestInfo>> {
        match self.db.get_friend_requests(user_id).await {
            Ok(list) => RequestResponse::ok("获取成功", list),
            Err(e) => {
                error!("获取好友申请失败: {}", e);
                RequestResponse::err("服务器内部错误")
            }
        }
    }

    pub async fn accept_friend_request(&self, user_id: u32, from_user_id: u32) -> RequestResponse<()> {
        if user_id == from_user_id {
            return RequestResponse::bad_request("无效的好友申请");
        }
        match self.db.accept_friend_request(user_id, from_user_id).await {
            Ok(()) => {
                self.cache.invalidate_friends(user_id).await;
                self.cache.invalidate_friends(from_user_id).await;
                RequestResponse::ok("已同意好友申请", ())
            }
            Err(crate::db::error::DBError::NotFound) => RequestResponse::not_found(),
            Err(e) => {
                error!("同意好友申请失败: {}", e);
                RequestResponse::err("服务器内部错误")
            }
        }
    }

    pub async fn reject_friend_request(&self, user_id: u32, from_user_id: u32) -> RequestResponse<()> {
        match self.db.reject_friend_request(user_id, from_user_id).await {
            Ok(()) => RequestResponse::ok("已拒绝好友申请", ()),
            Err(e) => {
                error!("拒绝好友申请失败: {}", e);
                RequestResponse::err("服务器内部错误")
            }
        }
    }

    pub async fn delete_friend(&self, user_id: u32, friend_id: u32) -> RequestResponse<()> {
        if user_id == friend_id {
            return RequestResponse::bad_request("无效操作");
        }
        match self.db.delete_friendship(user_id, friend_id).await {
            Ok(()) => {
                self.cache.invalidate_friends(user_id).await;
                self.cache.invalidate_friends(friend_id).await;
                RequestResponse::ok("删除成功", ())
            }
            Err(e) => {
                error!("删除好友失败: {}", e);
                RequestResponse::err("服务器内部错误")
            }
        }
    }

}