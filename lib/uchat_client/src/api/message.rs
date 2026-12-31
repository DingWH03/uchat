use std::collections::HashMap;

use std::sync::Arc;
use std::sync::atomic::{AtomicBool, Ordering};

use super::ApiClient;
use uchat_model::{
    ConversationMuteInfo, ConversationReadCursor, FavoriteMessage, GlobalSearchHit, IdMessagePair,
    MarkConversationRead, MediaUploadTicket, MessageChange, MessageReactionUpdate,
    NotificationSettings, ReactionGroup, SessionMessage,
    request::{
        AfterTimestampQuery, ConversationMuteRequest, ConversationReactionsQuery,
        ConversationReadQuery, ExportMessagesQuery, FavoriteMessageRequest, FavoritesQuery,
        ForwardMessageItem, ForwardMessagesRequest, ForwardTarget, GlobalSearchQuery,
        MediaCommitRequest, MediaUploadTicketRequest, MessageChangeQuery, MessageReactionQuery,
        MessageRequest, PinMessageRequest, PinnedMessagesQuery, ServerSearchQuery,
        SetReactionRequest, UpdateNotificationSettingsRequest,
    },
};

impl ApiClient {
    pub async fn get_private_messages(
        &self,
        friend_id: u32,
        offset: u32,
    ) -> anyhow::Result<Vec<SessionMessage>> {
        let resp = self
            .client
            .get(self.url("/message/user"))
            .query(&MessageRequest {
                id: friend_id,
                offset,
            })
            .send()
            .await?;
        self.handle_response(resp).await
    }

    pub async fn get_latest_timestamp_with_user(
        &self,
        friend_id: u32,
    ) -> anyhow::Result<Option<i64>> {
        let resp = self
            .client
            .get(self.url(&format!("/message/user/{}/latest", friend_id)))
            .send()
            .await?;
        self.handle_response(resp).await
    }

    pub async fn get_latest_timestamps_of_all_private_chats(
        &self,
    ) -> anyhow::Result<HashMap<u32, i64>> {
        let resp = self
            .client
            .get(self.url("/message/user/latest"))
            .send()
            .await?;
        self.handle_response(resp).await
    }

    pub async fn get_latest_timestamp_of_all_private_messages(
        &self,
    ) -> anyhow::Result<Option<i64>> {
        let resp = self
            .client
            .get(self.url("/message/user/max"))
            .send()
            .await?;
        self.handle_response(resp).await
    }

    pub async fn get_private_messages_after(
        &self,
        friend_id: u32,
        timestamp: i64,
        after_id: Option<u64>,
        limit: u32,
    ) -> anyhow::Result<Vec<SessionMessage>> {
        let resp = self
            .client
            .get(self.url(&format!("/message/user/{}/after", friend_id)))
            .query(&AfterTimestampQuery {
                timestamp,
                after_id,
                limit,
            })
            .send()
            .await?;
        self.handle_response(resp).await
    }

    pub async fn get_all_private_messages_after(
        &self,
        timestamp: i64,
        after_id: Option<u64>,
        limit: u32,
    ) -> anyhow::Result<Vec<IdMessagePair>> {
        let resp = self
            .client
            .get(self.url("/message/user/after"))
            .query(&AfterTimestampQuery {
                timestamp,
                after_id,
                limit,
            })
            .send()
            .await?;
        self.handle_response(resp).await
    }

    pub async fn get_group_messages(
        &self,
        group_id: u32,
        offset: u32,
    ) -> anyhow::Result<Vec<SessionMessage>> {
        let resp = self
            .client
            .get(self.url("/message/group"))
            .query(&MessageRequest {
                id: group_id,
                offset,
            })
            .send()
            .await?;
        self.handle_response(resp).await
    }

    pub async fn get_latest_timestamp_of_group(
        &self,
        group_id: u32,
    ) -> anyhow::Result<Option<i64>> {
        let resp = self
            .client
            .get(self.url(&format!("/message/group/{}/latest", group_id)))
            .send()
            .await?;
        self.handle_response(resp).await
    }

    pub async fn get_latest_timestamps_of_all_groups(&self) -> anyhow::Result<HashMap<u32, i64>> {
        let resp = self
            .client
            .get(self.url("/message/group/latest"))
            .send()
            .await?;
        self.handle_response(resp).await
    }

    pub async fn get_latest_timestamp_of_all_group_messages(&self) -> anyhow::Result<Option<i64>> {
        let resp = self
            .client
            .get(self.url("/message/group/max"))
            .send()
            .await?;
        self.handle_response(resp).await
    }

    pub async fn get_group_messages_after(
        &self,
        group_id: u32,
        timestamp: i64,
        after_id: Option<u64>,
        limit: u32,
    ) -> anyhow::Result<Vec<SessionMessage>> {
        let resp = self
            .client
            .get(self.url(&format!("/message/group/{}/after", group_id)))
            .query(&AfterTimestampQuery {
                timestamp,
                after_id,
                limit,
            })
            .send()
            .await?;
        self.handle_response(resp).await
    }

    pub async fn get_all_group_messages_after(
        &self,
        timestamp: i64,
        after_id: Option<u64>,
        limit: u32,
    ) -> anyhow::Result<Vec<IdMessagePair>> {
        let resp = self
            .client
            .get(self.url("/message/group/after"))
            .query(&AfterTimestampQuery {
                timestamp,
                after_id,
                limit,
            })
            .send()
            .await?;
        self.handle_response(resp).await
    }

    /// 上传媒体文件并发送媒体消息（multipart: peer_id / is_group / file）。
    pub async fn send_media(
        &self,
        peer_id: u32,
        is_group: bool,
        file_name: &str,
        bytes: Vec<u8>,
    ) -> anyhow::Result<SessionMessage> {
        let part = reqwest::multipart::Part::bytes(bytes)
            .file_name(file_name.to_string())
            .mime_str("application/octet-stream")?;
        let form = reqwest::multipart::Form::new()
            .text("peer_id", peer_id.to_string())
            .text("is_group", if is_group { "true" } else { "false" })
            .part("file", part);
        let resp = self
            .client
            .post(self.url("/message/media"))
            .multipart(form)
            .send()
            .await?;
        self.handle_response(resp).await
    }

    pub async fn create_media_upload_ticket(
        &self,
        peer_id: u32,
        is_group: bool,
        file_name: &str,
        size: u64,
    ) -> anyhow::Result<MediaUploadTicket> {
        let body = MediaUploadTicketRequest {
            peer_id,
            is_group,
            file_name: file_name.to_string(),
            size,
        };
        let resp = self
            .client
            .post(self.url("/message/media/ticket"))
            .json(&body)
            .send()
            .await?;
        self.handle_response(resp).await
    }

    pub async fn commit_media_upload(
        &self,
        peer_id: u32,
        is_group: bool,
        file_name: &str,
        object_path: &str,
    ) -> anyhow::Result<SessionMessage> {
        let body = MediaCommitRequest {
            peer_id,
            is_group,
            file_name: file_name.to_string(),
            object_path: object_path.to_string(),
        };
        let resp = self
            .client
            .post(self.url("/message/media/commit"))
            .json(&body)
            .send()
            .await?;
        self.handle_response(resp).await
    }

    fn upload_stream(
        data: bytes::Bytes,
        cancelled: Arc<AtomicBool>,
        on_progress: Arc<dyn Fn(u64, u64) + Send + Sync>,
    ) -> impl futures_util::Stream<Item = Result<http_body::Frame<bytes::Bytes>, std::io::Error>>
    + Send
    + 'static {
        let state = (data, 0u64, cancelled, on_progress);
        futures_util::stream::unfold(state, |(data, sent, cancelled, on_progress)| async move {
            if cancelled.load(Ordering::Relaxed) {
                return Some((
                    Err::<http_body::Frame<bytes::Bytes>, std::io::Error>(std::io::Error::new(
                        std::io::ErrorKind::Interrupted,
                        "upload cancelled",
                    )),
                    (bytes::Bytes::new(), sent, cancelled, on_progress),
                ));
            }
            let total = data.len() as u64;
            if sent >= total {
                return None;
            }
            let end = (sent + 64 * 1024).min(total);
            let chunk = data.slice(sent as usize..end as usize);
            on_progress(end, total);
            Some((
                Ok::<http_body::Frame<bytes::Bytes>, std::io::Error>(http_body::Frame::data(chunk)),
                (data, end, cancelled, on_progress),
            ))
        })
    }

    async fn put_direct_upload(
        &self,
        ticket: &MediaUploadTicket,
        bytes: bytes::Bytes,
        cancelled: Arc<AtomicBool>,
        on_progress: Arc<dyn Fn(u64, u64) + Send + Sync>,
    ) -> anyhow::Result<()> {
        let url = ticket
            .upload_url
            .as_deref()
            .ok_or_else(|| anyhow::anyhow!("missing upload_url"))?;
        let method =
            reqwest::Method::from_bytes(ticket.method.as_deref().unwrap_or("PUT").as_bytes())?;
        let total = bytes.len() as u64;
        on_progress(0, total);
        let body = reqwest::Body::wrap(http_body_util::StreamBody::new(Self::upload_stream(
            bytes,
            cancelled.clone(),
            on_progress,
        )));
        let mut req = self
            .client
            .request(method, url)
            .header(reqwest::header::CONTENT_LENGTH, total)
            .header(reqwest::header::CONTENT_TYPE, &ticket.content_type)
            .body(body);
        for header in &ticket.headers {
            if header.name.eq_ignore_ascii_case("host")
                || header.name.eq_ignore_ascii_case("content-length")
                || header.name.eq_ignore_ascii_case("content-type")
            {
                continue;
            }
            req = req.header(&header.name, &header.value);
        }
        let fut = req.send();
        tokio::pin!(fut);
        let resp = tokio::select! {
            res = &mut fut => res?,
            _ = async {
                loop {
                    if cancelled.load(Ordering::Relaxed) {
                        break;
                    }
                    tokio::time::sleep(std::time::Duration::from_millis(50)).await;
                }
            } => {
                return Err(anyhow::anyhow!("upload cancelled"));
            }
        };
        if !resp.status().is_success() {
            anyhow::bail!("direct upload failed: HTTP {}", resp.status());
        }
        Ok(())
    }

    /// 流式上传媒体（优先预签名直传；回退分块 multipart + 进度回调 + 可取消）。
    pub async fn send_media_with_progress<F>(
        &self,
        peer_id: u32,
        is_group: bool,
        file_name: &str,
        bytes: bytes::Bytes,
        cancelled: Arc<AtomicBool>,
        on_progress: F,
    ) -> anyhow::Result<SessionMessage>
    where
        F: Fn(u64, u64) + Send + Sync + 'static,
    {
        let total = bytes.len() as u64;
        let on_progress: Arc<dyn Fn(u64, u64) + Send + Sync> = Arc::new(on_progress);
        on_progress(0, total);

        // 优先尝试预签名直传；本地存储或不支持时回退到服务端 multipart。
        match self
            .create_media_upload_ticket(peer_id, is_group, file_name, total)
            .await
        {
            Ok(ticket) if ticket.direct && ticket.upload_url.is_some() => {
                let upload_result = self
                    .put_direct_upload(
                        &ticket,
                        bytes.clone(),
                        cancelled.clone(),
                        on_progress.clone(),
                    )
                    .await;
                if let Err(e) = upload_result {
                    if cancelled.load(Ordering::Relaxed) {
                        return Err(anyhow::anyhow!("upload cancelled"));
                    }
                    log::warn!(
                        "direct media upload failed, falling back to multipart: {}",
                        e
                    );
                } else {
                    match self
                        .commit_media_upload(peer_id, is_group, file_name, &ticket.object_path)
                        .await
                    {
                        Ok(message) => return Ok(message),
                        Err(e) => {
                            if cancelled.load(Ordering::Relaxed) {
                                return Err(anyhow::anyhow!("upload cancelled"));
                            }
                            log::warn!(
                                "direct media commit failed, falling back to multipart: {}",
                                e
                            );
                        }
                    }
                }
            }
            Ok(_) => {}
            Err(e) => {
                log::debug!("media upload ticket unavailable, using multipart: {}", e);
            }
        }

        on_progress(0, total);
        let body = reqwest::Body::wrap(http_body_util::StreamBody::new(Self::upload_stream(
            bytes,
            cancelled.clone(),
            on_progress,
        )));
        let part = reqwest::multipart::Part::stream_with_length(body, total)
            .file_name(file_name.to_string())
            .mime_str("application/octet-stream")?;
        let form = reqwest::multipart::Form::new()
            .text("peer_id", peer_id.to_string())
            .text("is_group", if is_group { "true" } else { "false" })
            .part("file", part);
        let send_fut = self
            .client
            .post(self.url("/message/media"))
            .multipart(form)
            .send();
        tokio::pin!(send_fut);
        let resp = tokio::select! {
            res = &mut send_fut => res?,
            _ = async {
                loop {
                    if cancelled.load(Ordering::Relaxed) {
                        break;
                    }
                    tokio::time::sleep(std::time::Duration::from_millis(50)).await;
                }
            } => {
                return Err(anyhow::anyhow!("upload cancelled"));
            }
        };
        self.handle_response(resp).await
    }

    pub async fn mark_conversation_read(
        &self,
        peer_id: u32,
        is_group: bool,
        message_id: u64,
        timestamp: i64,
    ) -> anyhow::Result<()> {
        let body = MarkConversationRead {
            peer_id,
            is_group,
            message_id,
            timestamp,
        };
        let resp = self
            .client
            .post(self.url("/message/read"))
            .json(&body)
            .send()
            .await?;
        self.handle_empty_response(resp).await
    }

    pub async fn get_conversation_read(
        &self,
        peer_id: u32,
        is_group: bool,
    ) -> anyhow::Result<Option<ConversationReadCursor>> {
        let resp = self
            .client
            .get(self.url("/message/read"))
            .query(&ConversationReadQuery { peer_id, is_group })
            .send()
            .await?;
        self.handle_response(resp).await
    }

    pub async fn get_message_changes(
        &self,
        since: i64,
        after_id: u64,
        after_group: bool,
        limit: u32,
    ) -> anyhow::Result<Vec<MessageChange>> {
        let resp = self
            .client
            .get(self.url("/message/changes"))
            .query(&MessageChangeQuery {
                since,
                after_id: Some(after_id),
                after_group: Some(after_group),
                limit,
            })
            .send()
            .await?;
        self.handle_response(resp).await
    }

    pub async fn set_message_reaction(
        &self,
        message_id: u64,
        is_group: bool,
        emoji: &str,
        enabled: bool,
    ) -> anyhow::Result<Vec<ReactionGroup>> {
        let body = SetReactionRequest {
            message_id,
            is_group,
            emoji: emoji.to_string(),
            enabled,
        };
        let resp = self
            .client
            .post(self.url("/message/reaction"))
            .json(&body)
            .send()
            .await?;
        self.handle_response(resp).await
    }

    pub async fn get_message_reactions(
        &self,
        message_id: u64,
        is_group: bool,
    ) -> anyhow::Result<Vec<ReactionGroup>> {
        let resp = self
            .client
            .get(self.url("/message/reaction"))
            .query(&MessageReactionQuery {
                message_id,
                is_group,
            })
            .send()
            .await?;
        self.handle_response(resp).await
    }

    pub async fn list_conversation_reactions(
        &self,
        peer_id: u32,
        is_group: bool,
    ) -> anyhow::Result<Vec<MessageReactionUpdate>> {
        let resp = self
            .client
            .get(self.url("/message/reactions"))
            .query(&ConversationReactionsQuery { peer_id, is_group })
            .send()
            .await?;
        self.handle_response(resp).await
    }

    pub async fn set_message_favorite(
        &self,
        message_id: u64,
        is_group: bool,
        favorite: bool,
    ) -> anyhow::Result<()> {
        let body = FavoriteMessageRequest {
            message_id,
            is_group,
            favorite,
        };
        let resp = self
            .client
            .post(self.url("/message/favorite"))
            .json(&body)
            .send()
            .await?;
        self.handle_empty_response(resp).await
    }

    pub async fn list_message_favorites(
        &self,
        before_ts: Option<i64>,
        before_id: Option<u64>,
        limit: u32,
    ) -> anyhow::Result<Vec<FavoriteMessage>> {
        let resp = self
            .client
            .get(self.url("/message/favorites"))
            .query(&FavoritesQuery {
                before_ts,
                before_id,
                limit,
            })
            .send()
            .await?;
        self.handle_response(resp).await
    }

    pub async fn set_message_pin(
        &self,
        message_id: u64,
        is_group: bool,
        pinned: bool,
    ) -> anyhow::Result<()> {
        let body = PinMessageRequest {
            message_id,
            is_group,
            pinned,
        };
        let resp = self
            .client
            .post(self.url("/message/pin"))
            .json(&body)
            .send()
            .await?;
        self.handle_empty_response(resp).await
    }

    pub async fn list_pinned_messages(
        &self,
        peer_id: u32,
        is_group: bool,
    ) -> anyhow::Result<Vec<SessionMessage>> {
        let resp = self
            .client
            .get(self.url("/message/pins"))
            .query(&PinnedMessagesQuery { peer_id, is_group })
            .send()
            .await?;
        self.handle_response(resp).await
    }

    pub async fn forward_messages(
        &self,
        messages: Vec<(u64, bool)>,
        targets: Vec<(u32, bool)>,
    ) -> anyhow::Result<Vec<SessionMessage>> {
        let body = ForwardMessagesRequest {
            messages: messages
                .into_iter()
                .map(|(message_id, is_group)| ForwardMessageItem {
                    message_id,
                    is_group,
                })
                .collect(),
            targets: targets
                .into_iter()
                .map(|(peer_id, is_group)| ForwardTarget { peer_id, is_group })
                .collect(),
        };
        let resp = self
            .client
            .post(self.url("/message/forward"))
            .json(&body)
            .send()
            .await?;
        self.handle_response(resp).await
    }

    pub async fn search_conversation_messages(
        &self,
        peer_id: u32,
        is_group: bool,
        query: &str,
        before_ts: Option<i64>,
        before_id: Option<u64>,
        limit: u32,
    ) -> anyhow::Result<Vec<SessionMessage>> {
        let resp = self
            .client
            .get(self.url("/message/search"))
            .query(&ServerSearchQuery {
                peer_id,
                is_group,
                q: query.to_string(),
                before_ts,
                before_id,
                limit,
            })
            .send()
            .await?;
        self.handle_response(resp).await
    }

    pub async fn search_global_messages(
        &self,
        query: &str,
        before_ts: Option<i64>,
        before_id: Option<u64>,
        before_group: Option<bool>,
        limit: u32,
    ) -> anyhow::Result<Vec<GlobalSearchHit>> {
        let resp = self
            .client
            .get(self.url("/message/search/global"))
            .query(&GlobalSearchQuery {
                q: query.to_string(),
                before_ts,
                before_id,
                before_group,
                limit,
            })
            .send()
            .await?;
        self.handle_response(resp).await
    }

    pub async fn export_conversation_messages(
        &self,
        peer_id: u32,
        is_group: bool,
        before_ts: Option<i64>,
        before_id: Option<u64>,
        limit: u32,
    ) -> anyhow::Result<Vec<SessionMessage>> {
        let resp = self
            .client
            .get(self.url("/message/export"))
            .query(&ExportMessagesQuery {
                peer_id,
                is_group,
                before_ts,
                before_id,
                limit,
            })
            .send()
            .await?;
        self.handle_response(resp).await
    }

    pub async fn get_notification_settings(&self) -> anyhow::Result<NotificationSettings> {
        let resp = self
            .client
            .get(self.url("/user/notification-settings"))
            .send()
            .await?;
        self.handle_response(resp).await
    }

    pub async fn update_notification_settings(
        &self,
        push_enabled: bool,
        dnd_until: Option<i64>,
    ) -> anyhow::Result<NotificationSettings> {
        self.update_notification_settings_full(
            push_enabled,
            dnd_until,
            None,
            None,
            None,
            None,
            None,
        )
        .await
    }

    #[allow(clippy::too_many_arguments)]
    pub async fn update_notification_settings_full(
        &self,
        push_enabled: bool,
        dnd_until: Option<i64>,
        notify_private: Option<bool>,
        notify_group: Option<bool>,
        quiet_start_minute: Option<u32>,
        quiet_end_minute: Option<u32>,
        timezone_offset_minutes: Option<i32>,
    ) -> anyhow::Result<NotificationSettings> {
        let body = UpdateNotificationSettingsRequest {
            push_enabled,
            dnd_until,
            notify_private,
            notify_group,
            quiet_start_minute,
            quiet_end_minute,
            timezone_offset_minutes,
        };
        let resp = self
            .client
            .put(self.url("/user/notification-settings"))
            .json(&body)
            .send()
            .await?;
        self.handle_response(resp).await
    }

    pub async fn get_conversation_mute(
        &self,
        peer_id: u32,
        is_group: bool,
    ) -> anyhow::Result<ConversationMuteInfo> {
        let resp = self
            .client
            .get(self.url("/message/mute"))
            .query(&ConversationReadQuery { peer_id, is_group })
            .send()
            .await?;
        self.handle_response(resp).await
    }

    pub async fn set_conversation_mute(
        &self,
        peer_id: u32,
        is_group: bool,
        muted: bool,
        muted_until: Option<i64>,
    ) -> anyhow::Result<ConversationMuteInfo> {
        let body = ConversationMuteRequest {
            peer_id,
            is_group,
            muted,
            muted_until,
        };
        let resp = self
            .client
            .post(self.url("/message/mute"))
            .json(&body)
            .send()
            .await?;
        self.handle_response(resp).await
    }
}
