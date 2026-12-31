//! PostgreSQL 消息存储实现，按职责拆分为历史查询、幂等写入、变更同步与已读/编辑模块。
use super::PgSqlDB;
use crate::db::{MessageDB, error::DBError};
use anyhow::Result;
use async_trait::async_trait;
use chrono::Utc;
use std::collections::HashMap;
use uchat_model::{
    ConversationReadCursor, FavoriteMessage, GlobalSearchHit, IdMessagePair, MessageChange,
    MessageMeta, MessageReactionUpdate, MessageType, ReactionGroup, SessionMessage,
};

mod changes;
mod history;
mod idempotency;
mod interactions;
mod read;

#[derive(sqlx::FromRow)]
pub(super) struct PgMessageRow {
    pub id: i64,
    pub sender_id: i32,
    pub timestamp: i64,
    pub message_type: MessageType,
    pub message: String,
    pub reply_to_message_id: Option<i64>,
    pub mentions: Vec<i32>,
}

impl PgMessageRow {
    pub fn into_session(self) -> SessionMessage {
        SessionMessage {
            message_id: self.id as u64,
            sender_id: self.sender_id as u32,
            timestamp: self.timestamp,
            message_type: self.message_type,
            message: self.message,
            reply_to_message_id: self.reply_to_message_id.and_then(|v| u64::try_from(v).ok()),
            mentions: mentions_to_u32(self.mentions),
        }
    }
}

#[derive(sqlx::FromRow)]
pub(super) struct PgPeerMessageRow {
    pub peer_id: i32,
    pub id: i64,
    pub sender_id: i32,
    pub timestamp: i64,
    pub message_type: MessageType,
    pub message: String,
    pub reply_to_message_id: Option<i64>,
    pub mentions: Vec<i32>,
}

impl PgPeerMessageRow {
    pub fn into_pair(self) -> IdMessagePair {
        IdMessagePair {
            id: self.peer_id as u32,
            message: SessionMessage {
                message_id: self.id as u64,
                sender_id: self.sender_id as u32,
                timestamp: self.timestamp,
                message_type: self.message_type,
                message: self.message,
                reply_to_message_id: self.reply_to_message_id.and_then(|v| u64::try_from(v).ok()),
                mentions: mentions_to_u32(self.mentions),
            },
        }
    }
}

pub(super) fn mentions_to_u32(values: Vec<i32>) -> Vec<u32> {
    values
        .into_iter()
        .filter_map(|v| u32::try_from(v).ok())
        .collect()
}

pub(super) fn mentions_to_i32(values: &[u32]) -> Vec<i32> {
    values
        .iter()
        .filter_map(|v| i32::try_from(*v).ok())
        .collect()
}

pub(super) fn pg_cursor_id(after_id: Option<u64>) -> i64 {
    after_id
        .and_then(|id| i64::try_from(id).ok())
        .unwrap_or(i64::MAX)
}

#[async_trait]
impl MessageDB for PgSqlDB {
    async fn add_message(
        &self,
        sender: u32,
        receiver: u32,
        message_type: MessageType,
        message: &str,
    ) -> Result<(i64, u64), DBError> {
        let now_ts = Utc::now().timestamp_millis();
        let (id,): (i64,) = sqlx::query_as(
            r#"
            INSERT INTO messages (sender_id, receiver_id, message_type, message, timestamp, updated_at)
            VALUES ($1, $2, $3::message_type, $4, $5, $5)
            RETURNING id
            "#,
        )
        .bind(sender as i32)
        .bind(receiver as i32)
        .bind(message_type.to_string())
        .bind(message)
        .bind(now_ts)
        .fetch_one(&self.pool)
        .await?;
        Ok((now_ts, id as u64))
    }

    async fn add_group_message(
        &self,
        group_id: u32,
        sender: u32,
        message_type: MessageType,
        message: &str,
    ) -> Result<(i64, u64), DBError> {
        let timestamp = Utc::now().timestamp_millis();
        let (id,): (i64,) = sqlx::query_as(
            r#"
            INSERT INTO ugroup_messages (group_id, sender_id, message_type, message, timestamp, updated_at)
            VALUES ($1, $2, $3::message_type, $4, $5, $5)
            RETURNING id
            "#,
        )
        .bind(group_id as i32)
        .bind(sender as i32)
        .bind(message_type.to_string())
        .bind(message)
        .bind(timestamp)
        .fetch_one(&self.pool)
        .await?;
        Ok((timestamp, id as u64))
    }

    async fn get_messages(
        &self,
        sender: u32,
        receiver: u32,
        offset: u32,
    ) -> Result<Vec<SessionMessage>, DBError> {
        self.pg_get_messages(sender, receiver, offset).await
    }

    async fn get_group_messages(
        &self,
        group_id: u32,
        offset: u32,
    ) -> Result<Vec<SessionMessage>, DBError> {
        self.pg_get_group_messages(group_id, offset).await
    }

    async fn get_latest_timestamp_of_group(&self, group_id: u32) -> Result<Option<i64>, DBError> {
        self.pg_get_latest_timestamp_of_group(group_id).await
    }

    async fn get_latest_timestamps_of_all_groups(
        &self,
        user_id: u32,
    ) -> Result<HashMap<u32, i64>, DBError> {
        self.pg_get_latest_timestamps_of_all_groups(user_id).await
    }

    async fn get_latest_timestamp_of_all_group_messages(
        &self,
        user_id: u32,
    ) -> Result<Option<i64>, DBError> {
        self.pg_get_latest_timestamp_of_all_group_messages(user_id)
            .await
    }

    async fn get_group_messages_after_timestamp(
        &self,
        group_id: u32,
        after: i64,
        after_id: Option<u64>,
        limit: u32,
    ) -> Result<Vec<SessionMessage>, DBError> {
        self.pg_get_group_messages_after_timestamp(group_id, after, after_id, limit)
            .await
    }

    async fn get_all_group_messages_after_timestamp(
        &self,
        user_id: u32,
        after: i64,
        after_id: Option<u64>,
        limit: u32,
    ) -> Result<Vec<IdMessagePair>, DBError> {
        self.pg_get_all_group_messages_after_timestamp(user_id, after, after_id, limit)
            .await
    }

    async fn get_latest_timestamp_with_user(
        &self,
        user1_id: u32,
        user2_id: u32,
    ) -> Result<Option<i64>, DBError> {
        self.pg_get_latest_timestamp_with_user(user1_id, user2_id)
            .await
    }

    async fn get_latest_timestamps_of_all_private_chats(
        &self,
        user_id: u32,
    ) -> Result<HashMap<u32, i64>, DBError> {
        self.pg_get_latest_timestamps_of_all_private_chats(user_id)
            .await
    }

    async fn get_latest_timestamp_of_all_private_messages(
        &self,
        user_id: u32,
    ) -> Result<Option<i64>, DBError> {
        self.pg_get_latest_timestamp_of_all_private_messages(user_id)
            .await
    }

    async fn get_private_messages_after_timestamp(
        &self,
        user1_id: u32,
        user2_id: u32,
        after: i64,
        after_id: Option<u64>,
        limit: u32,
    ) -> Result<Vec<SessionMessage>, DBError> {
        self.pg_get_private_messages_after_timestamp(user1_id, user2_id, after, after_id, limit)
            .await
    }

    async fn get_all_private_messages_after_timestamp(
        &self,
        user_id: u32,
        after: i64,
        after_id: Option<u64>,
        limit: u32,
    ) -> Result<Vec<IdMessagePair>, DBError> {
        self.pg_get_all_private_messages_after_timestamp(user_id, after, after_id, limit)
            .await
    }

    async fn mark_conversation_read(
        &self,
        user_id: u32,
        peer_id: u32,
        is_group: bool,
        message_id: u64,
        timestamp: i64,
    ) -> Result<(), DBError> {
        self.pg_mark_conversation_read(user_id, peer_id, is_group, message_id, timestamp)
            .await
    }

    async fn get_conversation_read(
        &self,
        user_id: u32,
        peer_id: u32,
        is_group: bool,
    ) -> Result<Option<ConversationReadCursor>, DBError> {
        self.pg_get_conversation_read(user_id, peer_id, is_group)
            .await
    }

    async fn get_message_meta(
        &self,
        message_id: u64,
        is_group: bool,
    ) -> Result<Option<MessageMeta>, DBError> {
        self.pg_get_message_meta(message_id, is_group).await
    }

    async fn update_message_content(
        &self,
        message_id: u64,
        is_group: bool,
        content: &str,
        recalled: bool,
    ) -> Result<u64, DBError> {
        self.pg_update_message_content(message_id, is_group, content, recalled)
            .await
    }

    async fn add_message_idempotent(
        &self,
        sender: u32,
        receiver: u32,
        message_type: MessageType,
        message: &str,
        client_id: u64,
    ) -> Result<(i64, u64, bool), DBError> {
        self.pg_add_message_idempotent(
            sender,
            receiver,
            message_type,
            message,
            client_id,
            None,
            &[],
        )
        .await
    }

    async fn add_message_idempotent_with_meta(
        &self,
        sender: u32,
        receiver: u32,
        message_type: MessageType,
        message: &str,
        client_id: u64,
        reply_to_message_id: Option<u64>,
        mentions: &[u32],
    ) -> Result<(i64, u64, bool), DBError> {
        self.pg_add_message_idempotent(
            sender,
            receiver,
            message_type,
            message,
            client_id,
            reply_to_message_id,
            mentions,
        )
        .await
    }

    async fn add_group_message_idempotent(
        &self,
        group_id: u32,
        sender: u32,
        message_type: MessageType,
        message: &str,
        client_id: u64,
    ) -> Result<(i64, u64, bool), DBError> {
        self.pg_add_group_message_idempotent(
            group_id,
            sender,
            message_type,
            message,
            client_id,
            None,
            &[],
        )
        .await
    }

    async fn add_group_message_idempotent_with_meta(
        &self,
        group_id: u32,
        sender: u32,
        message_type: MessageType,
        message: &str,
        client_id: u64,
        reply_to_message_id: Option<u64>,
        mentions: &[u32],
    ) -> Result<(i64, u64, bool), DBError> {
        self.pg_add_group_message_idempotent(
            group_id,
            sender,
            message_type,
            message,
            client_id,
            reply_to_message_id,
            mentions,
        )
        .await
    }

    async fn list_media_urls(&self) -> Result<std::collections::HashSet<String>, DBError> {
        self.pg_list_media_urls().await
    }

    async fn set_message_reaction(
        &self,
        user_id: u32,
        message_id: u64,
        is_group: bool,
        emoji: &str,
        enabled: bool,
    ) -> Result<Vec<ReactionGroup>, DBError> {
        self.pg_set_message_reaction(user_id, message_id, is_group, emoji, enabled)
            .await
    }

    async fn get_message_reactions(
        &self,
        message_id: u64,
        is_group: bool,
    ) -> Result<Vec<ReactionGroup>, DBError> {
        self.pg_get_message_reactions(message_id, is_group).await
    }

    async fn list_conversation_reactions(
        &self,
        user_id: u32,
        peer_id: u32,
        is_group: bool,
    ) -> Result<Vec<MessageReactionUpdate>, DBError> {
        self.pg_list_conversation_reactions(user_id, peer_id, is_group)
            .await
    }

    async fn set_message_favorite(
        &self,
        user_id: u32,
        message_id: u64,
        is_group: bool,
        peer_id: u32,
        favorite: bool,
        now: i64,
    ) -> Result<(), DBError> {
        self.pg_set_message_favorite(user_id, message_id, is_group, peer_id, favorite, now)
            .await
    }

    async fn list_message_favorites(
        &self,
        user_id: u32,
        before_ts: Option<i64>,
        before_id: Option<u64>,
        limit: u32,
    ) -> Result<Vec<FavoriteMessage>, DBError> {
        self.pg_list_message_favorites(user_id, before_ts, before_id, limit)
            .await
    }

    async fn set_message_pin(
        &self,
        user_id: u32,
        message_id: u64,
        is_group: bool,
        peer_id: u32,
        pinned: bool,
        now: i64,
    ) -> Result<(), DBError> {
        self.pg_set_message_pin(user_id, message_id, is_group, peer_id, pinned, now)
            .await
    }

    async fn list_pinned_messages(
        &self,
        user_id: u32,
        peer_id: u32,
        is_group: bool,
    ) -> Result<Vec<SessionMessage>, DBError> {
        self.pg_list_pinned_messages(user_id, peer_id, is_group)
            .await
    }

    async fn search_conversation_messages(
        &self,
        user_id: u32,
        peer_id: u32,
        is_group: bool,
        query: &str,
        before_ts: Option<i64>,
        before_id: Option<u64>,
        limit: u32,
    ) -> Result<Vec<SessionMessage>, DBError> {
        self.pg_search_conversation_messages(
            user_id, peer_id, is_group, query, before_ts, before_id, limit,
        )
        .await
    }

    async fn search_global_messages(
        &self,
        user_id: u32,
        query: &str,
        before_ts: Option<i64>,
        before_id: Option<u64>,
        before_group: Option<bool>,
        limit: u32,
    ) -> Result<Vec<GlobalSearchHit>, DBError> {
        self.pg_search_global_messages(user_id, query, before_ts, before_id, before_group, limit)
            .await
    }

    async fn export_conversation_messages(
        &self,
        user_id: u32,
        peer_id: u32,
        is_group: bool,
        before_ts: Option<i64>,
        before_id: Option<u64>,
        limit: u32,
    ) -> Result<Vec<SessionMessage>, DBError> {
        self.pg_export_conversation_messages(
            user_id, peer_id, is_group, before_ts, before_id, limit,
        )
        .await
    }

    async fn archive_messages_before(
        &self,
        cutoff_ms: i64,
        batch_size: u32,
    ) -> Result<(u64, u64), DBError> {
        self.pg_archive_messages_before(cutoff_ms, batch_size).await
    }

    async fn get_message_changes(
        &self,
        user_id: u32,
        since: i64,
        after_id: u64,
        after_group: bool,
        limit: u32,
    ) -> Result<Vec<MessageChange>, DBError> {
        self.pg_get_message_changes(user_id, since, after_id, after_group, limit)
            .await
    }
}
