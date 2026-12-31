use super::super::PgSqlDB;
use crate::db::error::DBError;
use chrono::Utc;
use sqlx::Row;
use std::collections::HashSet;
use uchat_model::{ConversationReadCursor, MessageMeta, MessageType};

impl PgSqlDB {
    pub(super) async fn pg_list_media_urls(&self) -> Result<HashSet<String>, DBError> {
        let rows: Vec<(String,)> = sqlx::query_as(
            "SELECT message FROM messages WHERE message_type <> 'text'
             UNION
             SELECT message FROM ugroup_messages WHERE message_type <> 'text'",
        )
        .fetch_all(&self.pool)
        .await?;
        Ok(rows.into_iter().map(|(url,)| url).collect())
    }

    pub(super) async fn pg_mark_conversation_read(
        &self,
        user_id: u32,
        peer_id: u32,
        is_group: bool,
        message_id: u64,
        timestamp: i64,
    ) -> Result<(), DBError> {
        sqlx::query(
            "INSERT INTO conversation_read_cursors
                (user_id, peer_id, is_group, last_read_message_id, last_read_timestamp)
             VALUES ($1, $2, $3, $4, $5)
             ON CONFLICT (user_id, peer_id, is_group) DO UPDATE SET
                last_read_message_id = GREATEST(conversation_read_cursors.last_read_message_id, EXCLUDED.last_read_message_id),
                last_read_timestamp = GREATEST(conversation_read_cursors.last_read_timestamp, EXCLUDED.last_read_timestamp),
                updated_at = CURRENT_TIMESTAMP",
        )
        .bind(user_id as i32)
        .bind(peer_id as i32)
        .bind(is_group)
        .bind(message_id as i64)
        .bind(timestamp)
        .execute(&self.pool)
        .await?;
        Ok(())
    }

    pub(super) async fn pg_get_conversation_read(
        &self,
        user_id: u32,
        peer_id: u32,
        is_group: bool,
    ) -> Result<Option<ConversationReadCursor>, DBError> {
        let row = sqlx::query(
            "SELECT peer_id, is_group, last_read_message_id, last_read_timestamp
             FROM conversation_read_cursors
             WHERE user_id = $1 AND peer_id = $2 AND is_group = $3",
        )
        .bind(user_id as i32)
        .bind(peer_id as i32)
        .bind(is_group)
        .fetch_optional(&self.pool)
        .await?;
        Ok(row.map(|r| ConversationReadCursor {
            peer_id: r.get::<i32, _>(0) as u32,
            is_group: r.get::<bool, _>(1),
            last_read_message_id: r.get::<i64, _>(2) as u64,
            last_read_timestamp: r.get::<i64, _>(3),
        }))
    }

    pub(super) async fn pg_get_message_meta(
        &self,
        message_id: u64,
        is_group: bool,
    ) -> Result<Option<MessageMeta>, DBError> {
        let row = if is_group {
            sqlx::query(
                "SELECT id, sender_id, group_id, message_type::text, timestamp, message
                 FROM ugroup_messages WHERE id = $1",
            )
            .bind(message_id as i64)
            .fetch_optional(&self.pool)
            .await?
        } else {
            sqlx::query(
                "SELECT id, sender_id, receiver_id, message_type::text, timestamp, message
                 FROM messages WHERE id = $1",
            )
            .bind(message_id as i64)
            .fetch_optional(&self.pool)
            .await?
        };
        Ok(row.map(|r| {
            let type_str: String = r.get(3);
            MessageMeta {
                message_id: r.get::<i64, _>(0) as u64,
                sender_id: r.get::<i32, _>(1) as u32,
                peer_id: r.get::<i32, _>(2) as u32,
                message_type: type_str.parse().unwrap_or(MessageType::Text),
                timestamp: r.get::<i64, _>(4),
                message: r.get::<String, _>(5),
            }
        }))
    }

    pub(super) async fn pg_update_message_content(
        &self,
        message_id: u64,
        is_group: bool,
        content: &str,
        recalled: bool,
    ) -> Result<u64, DBError> {
        let now = Utc::now().timestamp_millis();
        let result = if is_group {
            sqlx::query(
                "UPDATE ugroup_messages
                 SET message = $1, recalled = $2, edited_at = $3, updated_at = $3
                 WHERE id = $4",
            )
            .bind(content)
            .bind(recalled)
            .bind(now)
            .bind(message_id as i64)
            .execute(&self.pool)
            .await?
        } else {
            sqlx::query(
                "UPDATE messages
                 SET message = $1, recalled = $2, edited_at = $3, updated_at = $3
                 WHERE id = $4",
            )
            .bind(content)
            .bind(recalled)
            .bind(now)
            .bind(message_id as i64)
            .execute(&self.pool)
            .await?
        };
        Ok(result.rows_affected())
    }
}
