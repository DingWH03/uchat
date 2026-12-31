use std::collections::HashMap;

use std::sync::Arc;
use std::sync::atomic::{AtomicBool, Ordering};

use super::ApiClient;
use uchat_model::{
    ConversationReadCursor, IdMessagePair, MarkConversationRead, MessageChange, SessionMessage,
    request::{AfterTimestampQuery, ConversationReadQuery, MessageChangeQuery, MessageRequest},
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

    /// 流式上传媒体（分块 + 进度回调 + 可取消），保持 multipart 字段兼容。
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
        on_progress(0, total);
        let stream_state = (bytes, 0u64, cancelled.clone(), on_progress);
        let stream = futures_util::stream::unfold(
            stream_state,
            |(data, sent, cancelled, on_progress)| async move {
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
                    Ok::<http_body::Frame<bytes::Bytes>, std::io::Error>(http_body::Frame::data(
                        chunk,
                    )),
                    (data, end, cancelled, on_progress),
                ))
            },
        );
        let body = reqwest::Body::wrap(http_body_util::StreamBody::new(stream));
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
}
