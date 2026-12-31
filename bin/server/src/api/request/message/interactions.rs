//! 消息互动：表情回应、收藏、置顶、转发与会话内服务端搜索。
use log::error;
use uchat_model::{
    GlobalSearchHit, MessageMeta, MessageType, ReactionGroup, SessionMessage,
    frame::FrameCodec,
    message::ServerMessage,
    request::{
        ExportMessagesQuery, FavoritesQuery, ForwardMessagesRequest, ForwardTarget,
        GlobalSearchQuery, PinnedMessagesQuery, ServerSearchQuery, clamp_search_limit,
    },
};

use super::super::Request;
use uchat_model::request::RequestResponse;

impl Request {
    async fn message_context(
        &self,
        user_id: u32,
        message_id: u64,
        is_group: bool,
    ) -> Result<Option<(MessageMeta, u32)>, crate::db::error::DBError> {
        let meta = self.db.get_message_meta(message_id, is_group).await?;
        let Some(meta) = meta else {
            return Ok(None);
        };
        if is_group {
            if !self.is_group_member(meta.peer_id, user_id).await {
                return Ok(None);
            }
            Ok(Some((meta.clone(), meta.peer_id)))
        } else if user_id == meta.sender_id {
            Ok(Some((meta.clone(), meta.peer_id)))
        } else if user_id == meta.peer_id {
            Ok(Some((meta.clone(), meta.sender_id)))
        } else {
            Ok(None)
        }
    }

    async fn broadcast_reaction_update(
        &self,
        is_group: bool,
        message_id: u64,
        peer_id: u32,
        meta: &MessageMeta,
        reactions: &[ReactionGroup],
    ) {
        let frame = match (ServerMessage::MessageReactionsUpdated {
            message_id,
            is_group,
            reactions: reactions.to_vec(),
        })
        .to_frame()
        {
            Ok(frame) => frame,
            Err(e) => {
                error!("编码表情回应更新帧失败: {:?}", e);
                return;
            }
        };
        let recipients = if is_group {
            match self.get_group_member_ids(peer_id).await {
                Ok(ids) => ids,
                Err(e) => {
                    error!("获取群成员失败: {}", e);
                    return;
                }
            }
        } else {
            vec![meta.sender_id, meta.peer_id]
        };
        self.event_bus
            .broadcast_frame(&self.sessions, &recipients, frame)
            .await;
    }

    /// 添加/移除消息表情回应并广播更新。
    pub async fn set_message_reaction(
        &self,
        user_id: u32,
        message_id: u64,
        is_group: bool,
        emoji: &str,
        enabled: bool,
    ) -> RequestResponse<Vec<ReactionGroup>> {
        let trimmed = emoji.trim();
        if trimmed.is_empty()
            || trimmed.chars().count() > 16
            || trimmed.chars().any(|c| c.is_control())
        {
            return RequestResponse::bad_request("表情不合法");
        }
        let (meta, peer_id) = match self.message_context(user_id, message_id, is_group).await {
            Ok(Some(ctx)) => ctx,
            Ok(None) => return RequestResponse::not_found(),
            Err(e) => {
                error!("校验消息回应权限失败: {}", e);
                return RequestResponse::err("服务器内部错误");
            }
        };
        match self
            .db
            .set_message_reaction(user_id, message_id, is_group, trimmed, enabled)
            .await
        {
            Ok(reactions) => {
                self.broadcast_reaction_update(is_group, message_id, peer_id, &meta, &reactions)
                    .await;
                RequestResponse::ok("操作成功", reactions)
            }
            Err(e) => {
                error!("设置消息表情回应失败: {}", e);
                RequestResponse::err("服务器内部错误")
            }
        }
    }

    pub async fn get_message_reactions(
        &self,
        user_id: u32,
        message_id: u64,
        is_group: bool,
    ) -> RequestResponse<Vec<ReactionGroup>> {
        match self.message_context(user_id, message_id, is_group).await {
            Ok(Some(_)) => match self.db.get_message_reactions(message_id, is_group).await {
                Ok(list) => RequestResponse::ok("获取成功", list),
                Err(e) => {
                    error!("获取消息表情回应失败: {}", e);
                    RequestResponse::err("服务器内部错误")
                }
            },
            Ok(None) => RequestResponse::not_found(),
            Err(e) => {
                error!("校验消息访问权限失败: {}", e);
                RequestResponse::err("服务器内部错误")
            }
        }
    }

    pub async fn list_conversation_reactions(
        &self,
        user_id: u32,
        peer_id: u32,
        is_group: bool,
    ) -> RequestResponse<Vec<uchat_model::MessageReactionUpdate>> {
        if is_group && !self.is_group_member(peer_id, user_id).await {
            return RequestResponse::forbidden();
        }
        match self
            .db
            .list_conversation_reactions(user_id, peer_id, is_group)
            .await
        {
            Ok(list) => RequestResponse::ok("获取成功", list),
            Err(e) => {
                error!("获取会话表情回应失败: {}", e);
                RequestResponse::err("服务器内部错误")
            }
        }
    }

    pub async fn set_message_favorite(
        &self,
        user_id: u32,
        message_id: u64,
        is_group: bool,
        favorite: bool,
    ) -> RequestResponse<()> {
        let (_meta, peer_id) = match self.message_context(user_id, message_id, is_group).await {
            Ok(Some(ctx)) => ctx,
            Ok(None) => return RequestResponse::not_found(),
            Err(e) => {
                error!("校验收藏消息权限失败: {}", e);
                return RequestResponse::err("服务器内部错误");
            }
        };
        match self
            .db
            .set_message_favorite(
                user_id,
                message_id,
                is_group,
                peer_id,
                favorite,
                chrono::Utc::now().timestamp_millis(),
            )
            .await
        {
            Ok(()) => RequestResponse::ok(
                if favorite {
                    "已收藏"
                } else {
                    "已取消收藏"
                },
                (),
            ),
            Err(e) => {
                error!("更新消息收藏失败: {}", e);
                RequestResponse::err("服务器内部错误")
            }
        }
    }

    pub async fn list_message_favorites(
        &self,
        user_id: u32,
        query: &FavoritesQuery,
    ) -> RequestResponse<Vec<uchat_model::FavoriteMessage>> {
        match self
            .db
            .list_message_favorites(
                user_id,
                query.before_ts,
                query.before_id,
                query.limit.clamp(1, 100),
            )
            .await
        {
            Ok(list) => RequestResponse::ok("获取成功", list),
            Err(e) => {
                error!("获取消息收藏列表失败: {}", e);
                RequestResponse::err("服务器内部错误")
            }
        }
    }

    pub async fn set_message_pin(
        &self,
        user_id: u32,
        message_id: u64,
        is_group: bool,
        pinned: bool,
    ) -> RequestResponse<()> {
        let (_meta, peer_id) = match self.message_context(user_id, message_id, is_group).await {
            Ok(Some(ctx)) => ctx,
            Ok(None) => return RequestResponse::not_found(),
            Err(e) => {
                error!("校验置顶消息权限失败: {}", e);
                return RequestResponse::err("服务器内部错误");
            }
        };
        match self
            .db
            .set_message_pin(
                user_id,
                message_id,
                is_group,
                peer_id,
                pinned,
                chrono::Utc::now().timestamp_millis(),
            )
            .await
        {
            Ok(()) => RequestResponse::ok(
                if pinned {
                    "已置顶"
                } else {
                    "已取消置顶"
                },
                (),
            ),
            Err(e) => {
                error!("更新消息置顶失败: {}", e);
                RequestResponse::err("服务器内部错误")
            }
        }
    }

    pub async fn list_pinned_messages(
        &self,
        user_id: u32,
        query: &PinnedMessagesQuery,
    ) -> RequestResponse<Vec<SessionMessage>> {
        if query.is_group && !self.is_group_member(query.peer_id, user_id).await {
            return RequestResponse::forbidden();
        }
        match self
            .db
            .list_pinned_messages(user_id, query.peer_id, query.is_group)
            .await
        {
            Ok(list) => RequestResponse::ok("获取成功", list),
            Err(e) => {
                error!("获取置顶消息失败: {}", e);
                RequestResponse::err("服务器内部错误")
            }
        }
    }

    pub async fn search_conversation_messages(
        &self,
        user_id: u32,
        query: &ServerSearchQuery,
    ) -> RequestResponse<Vec<SessionMessage>> {
        let keyword = query.q.trim();
        if keyword.is_empty() {
            return RequestResponse::bad_request("搜索关键字不能为空");
        }
        if keyword.chars().count() > 100 {
            return RequestResponse::bad_request("搜索关键字过长");
        }
        if query.is_group && !self.is_group_member(query.peer_id, user_id).await {
            return RequestResponse::forbidden();
        }
        match self
            .db
            .search_conversation_messages(
                user_id,
                query.peer_id,
                query.is_group,
                keyword,
                query.before_ts,
                query.before_id,
                clamp_search_limit(query.limit),
            )
            .await
        {
            Ok(list) => RequestResponse::ok("获取成功", list),
            Err(e) => {
                error!("服务端会话搜索失败: {}", e);
                RequestResponse::err("服务器内部错误")
            }
        }
    }

    async fn broadcast_forwarded(
        &self,
        sender_id: u32,
        target: &ForwardTarget,
        message_type: MessageType,
        message_id: u64,
        content: &str,
        timestamp: i64,
    ) {
        let (frame, recipients) = if target.is_group {
            let server_message = match message_type {
                MessageType::Text => ServerMessage::SendGroupMessage {
                    message_id,
                    sender: sender_id,
                    group_id: target.peer_id,
                    message: content.to_string(),
                    timestamp,
                    reply_to_message_id: None,
                    mentions: Vec::new(),
                },
                _ => ServerMessage::GroupMediaMessage {
                    message_id,
                    sender: sender_id,
                    group_id: target.peer_id,
                    message_type,
                    message: content.to_string(),
                    timestamp,
                },
            };
            let Ok(frame) = server_message.to_frame() else {
                return;
            };
            let recipients = match self.get_group_member_ids(target.peer_id).await {
                Ok(ids) => ids,
                Err(e) => {
                    error!("转发时获取群成员失败: {}", e);
                    return;
                }
            };
            (frame, recipients)
        } else {
            let server_message = match message_type {
                MessageType::Text => ServerMessage::SendMessage {
                    message_id,
                    sender: sender_id,
                    receiver: target.peer_id,
                    message: content.to_string(),
                    timestamp,
                    reply_to_message_id: None,
                },
                _ => ServerMessage::MediaMessage {
                    message_id,
                    sender: sender_id,
                    receiver: target.peer_id,
                    message_type,
                    message: content.to_string(),
                    timestamp,
                },
            };
            let Ok(frame) = server_message.to_frame() else {
                return;
            };
            (frame, vec![sender_id, target.peer_id])
        };
        self.event_bus
            .broadcast_frame(&self.sessions, &recipients, frame)
            .await;
    }

    /// 转发消息（支持多选源消息与多目标会话/群）。
    pub async fn forward_messages(
        &self,
        user_id: u32,
        request: &ForwardMessagesRequest,
    ) -> RequestResponse<Vec<SessionMessage>> {
        if request.messages.is_empty() || request.messages.len() > 20 {
            return RequestResponse::bad_request("转发消息数量非法");
        }
        if request.targets.is_empty() || request.targets.len() > 20 {
            return RequestResponse::bad_request("转发目标数量非法");
        }
        let mut sources = Vec::new();
        let mut seen = std::collections::HashSet::new();
        for item in &request.messages {
            if !seen.insert((item.is_group, item.message_id)) {
                continue;
            }
            let meta = match self
                .message_context(user_id, item.message_id, item.is_group)
                .await
            {
                Ok(Some((meta, _))) => meta,
                Ok(None) => return RequestResponse::not_found(),
                Err(e) => {
                    error!("读取转发源消息失败: {}", e);
                    return RequestResponse::err("服务器内部错误");
                }
            };
            if meta.message == uchat_model::message::RECALLED_MESSAGE_TEXT {
                continue;
            }
            sources.push(meta);
        }
        if sources.is_empty() {
            return RequestResponse::bad_request("没有可转发的消息");
        }
        let mut targets = Vec::new();
        let mut seen_targets = std::collections::HashSet::new();
        for target in &request.targets {
            if !seen_targets.insert((target.is_group, target.peer_id)) {
                continue;
            }
            if target.is_group {
                match self.get_group_member_ids(target.peer_id).await {
                    Ok(ids) if ids.contains(&user_id) => {}
                    Ok(_) => return RequestResponse::forbidden(),
                    Err(e) => {
                        error!("校验转发目标群失败: {}", e);
                        return RequestResponse::err("服务器内部错误");
                    }
                }
                if let Some(reason) = self.group_send_denied_reason(target.peer_id, user_id).await {
                    return RequestResponse::bad_request(reason);
                }
            } else {
                if target.peer_id == user_id {
                    return RequestResponse::bad_request("不能转发给自己");
                }
                match self.db.get_userinfo(target.peer_id).await {
                    Ok(Some(_)) => {}
                    Ok(None) => return RequestResponse::bad_request("转发目标用户不存在"),
                    Err(e) => {
                        error!("校验转发目标用户失败: {}", e);
                        return RequestResponse::err("服务器内部错误");
                    }
                }
            }
            targets.push(target.clone());
        }

        let mut created = Vec::new();
        for source in &sources {
            for target in &targets {
                let result = if target.is_group {
                    self.db
                        .add_group_message(
                            target.peer_id,
                            user_id,
                            source.message_type,
                            &source.message,
                        )
                        .await
                } else {
                    self.db
                        .add_message(
                            user_id,
                            target.peer_id,
                            source.message_type,
                            &source.message,
                        )
                        .await
                };
                match result {
                    Ok((timestamp, message_id)) => {
                        self.broadcast_forwarded(
                            user_id,
                            target,
                            source.message_type,
                            message_id,
                            &source.message,
                            timestamp,
                        )
                        .await;
                        created.push(SessionMessage {
                            message_id,
                            message_type: source.message_type,
                            sender_id: user_id,
                            message: source.message.clone(),
                            timestamp,
                            reply_to_message_id: None,
                            mentions: Vec::new(),
                        });
                    }
                    Err(e) => {
                        error!("转发消息写入失败: {}", e);
                        return RequestResponse::err("服务器内部错误");
                    }
                }
            }
        }
        RequestResponse::ok("转发成功", created)
    }

    pub async fn search_global_messages(
        &self,
        user_id: u32,
        query: &GlobalSearchQuery,
    ) -> RequestResponse<Vec<GlobalSearchHit>> {
        let keyword = query.q.trim();
        if keyword.is_empty() {
            return RequestResponse::bad_request("搜索关键字不能为空");
        }
        if keyword.chars().count() > 100 {
            return RequestResponse::bad_request("搜索关键字过长");
        }
        match self
            .db
            .search_global_messages(
                user_id,
                keyword,
                query.before_ts,
                query.before_id,
                query.before_group,
                clamp_search_limit(query.limit),
            )
            .await
        {
            Ok(list) => RequestResponse::ok("获取成功", list),
            Err(e) => {
                error!("全局服务端搜索失败: {}", e);
                RequestResponse::err("服务器内部错误")
            }
        }
    }

    pub async fn export_conversation_messages(
        &self,
        user_id: u32,
        query: &ExportMessagesQuery,
    ) -> RequestResponse<Vec<SessionMessage>> {
        if query.is_group && !self.is_group_member(query.peer_id, user_id).await {
            return RequestResponse::forbidden();
        }
        match self
            .db
            .export_conversation_messages(
                user_id,
                query.peer_id,
                query.is_group,
                query.before_ts,
                query.before_id,
                query.limit.clamp(1, 500),
            )
            .await
        {
            Ok(list) => RequestResponse::ok("获取成功", list),
            Err(e) => {
                error!("导出会话消息失败: {}", e);
                RequestResponse::err("服务器内部错误")
            }
        }
    }
}
