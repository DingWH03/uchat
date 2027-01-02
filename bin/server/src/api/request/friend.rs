use log::error;
use uchat_model::{
    FriendRequestOverview, UserSimpleInfo, UserSimpleInfoWithStatus, UserStatus,
    event::{ActorKind, Event, EventContent, EventKind, content::private::ProfileInfo},
    frame::FrameCodec,
    message::ServerMessage,
    request::RequestResponse,
};

use super::Request;

impl Request {
    /// 通知指定用户刷新通讯录/好友申请列表（复用 UpdateProfile 事件，仅用于触发客户端刷新）。
    async fn notify_friend_requests_updated(&self, actor_user_id: u32, targets: &[u32]) {
        if targets.is_empty() {
            return;
        }
        let event = Event {
            event_id: Event::next_id(),
            timestamp: chrono::Utc::now().timestamp_millis(),
            actor_kind: ActorKind::User,
            actor_user_id: Some(actor_user_id),
            actor_group_id: None,
            event_kind: EventKind::UpdateProfile,
            content: Some(EventContent::UpdateProfile(ProfileInfo {
                user_id: Some(actor_user_id),
                group_id: None,
            })),
        };
        match ServerMessage::Event(event.to_public()).to_frame() {
            Ok(frame) => {
                self.event_bus
                    .broadcast_frame(&self.sessions, targets, frame)
                    .await;
            }
            Err(e) => log::warn!("广播好友申请更新事件失败: {}", e),
        }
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

        let ids: Vec<u32> = friends.iter().map(|f| f.user_id).collect();
        let online = self.sessions.get_online_user_ids(&ids).await;
        let result = friends
            .into_iter()
            .map(|friend| UserSimpleInfoWithStatus {
                online: online.contains(&friend.user_id),
                base: friend,
            })
            .collect();

        RequestResponse::ok("获取成功", result)
    }

    /// 批量查询用户在线状态，返回 `Vec<UserStatus>`
    pub async fn get_status_by_userids(
        &self,
        user_ids: &[u32],
    ) -> RequestResponse<Vec<UserStatus>> {
        if user_ids.len() > 500 {
            return RequestResponse::bad_request("查询用户数量超出限制");
        }
        let online = self.sessions.get_online_user_ids(user_ids).await;
        let result = user_ids
            .iter()
            .map(|&user_id| UserStatus {
                user_id,
                online: online.contains(&user_id),
            })
            .collect();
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
                        self.notify_friend_requests_updated(user_id, &[friend_id])
                            .await;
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
            Ok(()) => {
                self.notify_friend_requests_updated(user_id, &[friend_id])
                    .await;
                RequestResponse::ok("好友申请已发送", ())
            }
            Err(e) => {
                error!("创建好友申请失败: {}", e);
                RequestResponse::err("服务器内部错误")
            }
        }
    }

    pub async fn get_friend_requests(
        &self,
        user_id: u32,
    ) -> RequestResponse<Vec<uchat_model::FriendRequestInfo>> {
        match self.db.get_friend_requests(user_id).await {
            Ok(list) => RequestResponse::ok("获取成功", list),
            Err(e) => {
                error!("获取好友申请失败: {}", e);
                RequestResponse::err("服务器内部错误")
            }
        }
    }

    /// 好友申请完整概览：待处理收到、待处理发出与历史记录。
    pub async fn get_friend_requests_overview(
        &self,
        user_id: u32,
    ) -> RequestResponse<FriendRequestOverview> {
        let incoming = match self.db.get_incoming_friend_request_records(user_id).await {
            Ok(list) => list,
            Err(e) => {
                error!("获取收到的好友申请失败: {}", e);
                return RequestResponse::err("服务器内部错误");
            }
        };
        let outgoing = match self.db.get_outgoing_friend_request_records(user_id).await {
            Ok(list) => list,
            Err(e) => {
                error!("获取发出的好友申请失败: {}", e);
                return RequestResponse::err("服务器内部错误");
            }
        };
        let history = match self.db.get_friend_request_history(user_id).await {
            Ok(list) => list,
            Err(e) => {
                error!("获取好友申请历史失败: {}", e);
                return RequestResponse::err("服务器内部错误");
            }
        };
        RequestResponse::ok(
            "获取成功",
            FriendRequestOverview {
                incoming,
                outgoing,
                history,
            },
        )
    }

    pub async fn accept_friend_request(
        &self,
        user_id: u32,
        from_user_id: u32,
    ) -> RequestResponse<()> {
        if user_id == from_user_id {
            return RequestResponse::bad_request("无效的好友申请");
        }
        match self.db.accept_friend_request(user_id, from_user_id).await {
            Ok(()) => {
                self.cache.invalidate_friends(user_id).await;
                self.cache.invalidate_friends(from_user_id).await;
                self.notify_friend_requests_updated(user_id, &[from_user_id])
                    .await;
                RequestResponse::ok("已同意好友申请", ())
            }
            Err(crate::db::error::DBError::NotFound) => RequestResponse::not_found(),
            Err(e) => {
                error!("同意好友申请失败: {}", e);
                RequestResponse::err("服务器内部错误")
            }
        }
    }

    pub async fn reject_friend_request(
        &self,
        user_id: u32,
        from_user_id: u32,
    ) -> RequestResponse<()> {
        match self.db.reject_friend_request(user_id, from_user_id).await {
            Ok(()) => {
                self.notify_friend_requests_updated(user_id, &[from_user_id])
                    .await;
                RequestResponse::ok("已拒绝好友申请", ())
            }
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
