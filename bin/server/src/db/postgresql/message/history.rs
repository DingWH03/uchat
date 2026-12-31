use super::super::PgSqlDB;
use super::{PgMessageRow, PgPeerMessageRow, pg_cursor_id};
use crate::db::error::DBError;
use anyhow::Result;
use std::collections::HashMap;
use uchat_model::{IdMessagePair, SessionMessage};

impl PgSqlDB {
    pub(super) async fn pg_get_messages(
        &self,
        sender: u32,
        receiver: u32,
        offset: u32,
    ) -> Result<Vec<SessionMessage>, DBError> {
        let limit = 30i64;
        let offset_rows = (offset * 30) as i64;
        let rows = sqlx::query_as::<_, PgMessageRow>(
            r#"
            SELECT id, sender_id, timestamp, message_type, message, reply_to_message_id, mentions
            FROM messages
            WHERE (sender_id = $1 AND receiver_id = $2)
               OR (sender_id = $3 AND receiver_id = $4)
            ORDER BY timestamp ASC, id ASC
            LIMIT $5 OFFSET $6
            "#,
        )
        .bind(sender as i32)
        .bind(receiver as i32)
        .bind(receiver as i32)
        .bind(sender as i32)
        .bind(limit)
        .bind(offset_rows)
        .fetch_all(&self.pool)
        .await?;
        Ok(rows.into_iter().map(PgMessageRow::into_session).collect())
    }

    pub(super) async fn pg_get_group_messages(
        &self,
        group_id: u32,
        offset: u32,
    ) -> Result<Vec<SessionMessage>, DBError> {
        let limit = 30i64;
        let offset_rows = (offset * 30) as i64;
        let rows = sqlx::query_as::<_, PgMessageRow>(
            r#"
            SELECT id, sender_id, timestamp, message_type, message, reply_to_message_id, mentions
            FROM ugroup_messages
            WHERE group_id = $1
            ORDER BY timestamp ASC, id ASC
            LIMIT $2 OFFSET $3
            "#,
        )
        .bind(group_id as i32)
        .bind(limit)
        .bind(offset_rows)
        .fetch_all(&self.pool)
        .await?;
        Ok(rows.into_iter().map(PgMessageRow::into_session).collect())
    }

    pub(super) async fn pg_get_latest_timestamp_of_group(
        &self,
        group_id: u32,
    ) -> Result<Option<i64>, DBError> {
        let ts: Option<i64> = sqlx::query_scalar(
            "SELECT timestamp FROM ugroup_messages WHERE group_id = $1 ORDER BY timestamp DESC, id DESC LIMIT 1",
        )
        .bind(group_id as i32)
        .fetch_optional(&self.pool)
        .await?;
        Ok(ts)
    }

    pub(super) async fn pg_get_latest_timestamps_of_all_groups(
        &self,
        user_id: u32,
    ) -> Result<HashMap<u32, i64>, DBError> {
        let rows: Vec<(i32, i64)> = sqlx::query_as(
            r#"
            SELECT m.group_id, MAX(m.timestamp)::bigint
            FROM ugroup_messages m
            JOIN group_members gm ON gm.group_id = m.group_id
            WHERE gm.user_id = $1
            GROUP BY m.group_id
            "#,
        )
        .bind(user_id as i32)
        .fetch_all(&self.pool)
        .await?;
        Ok(rows.into_iter().map(|(gid, ts)| (gid as u32, ts)).collect())
    }

    pub(super) async fn pg_get_latest_timestamp_of_all_group_messages(
        &self,
        user_id: u32,
    ) -> Result<Option<i64>, DBError> {
        let ts: Option<i64> = sqlx::query_scalar(
            r#"
            SELECT MAX(m.timestamp)::bigint
            FROM ugroup_messages m
            JOIN group_members gm ON m.group_id = gm.group_id
            WHERE gm.user_id = $1
            "#,
        )
        .bind(user_id as i32)
        .fetch_one(&self.pool)
        .await?;
        Ok(ts)
    }

    pub(super) async fn pg_get_group_messages_after_timestamp(
        &self,
        group_id: u32,
        after: i64,
        after_id: Option<u64>,
        limit: u32,
    ) -> Result<Vec<SessionMessage>, DBError> {
        let rows = if after_id.is_some() {
            sqlx::query_as::<_, PgMessageRow>(
                r#"
                SELECT id, sender_id, timestamp, message_type, message, reply_to_message_id, mentions
                FROM ugroup_messages
                WHERE group_id = $1
                  AND (timestamp > $2 OR (timestamp = $2 AND id > $3))
                ORDER BY timestamp ASC, id ASC
                LIMIT $4
                "#,
            )
            .bind(group_id as i32)
            .bind(after)
            .bind(pg_cursor_id(after_id))
            .bind(limit as i64)
            .fetch_all(&self.pool)
            .await?
        } else {
            sqlx::query_as::<_, PgMessageRow>(
                r#"
                SELECT id, sender_id, timestamp, message_type, message, reply_to_message_id, mentions
                FROM ugroup_messages
                WHERE group_id = $1 AND timestamp > $2
                ORDER BY timestamp ASC, id ASC
                LIMIT $3
                "#,
            )
            .bind(group_id as i32)
            .bind(after)
            .bind(limit as i64)
            .fetch_all(&self.pool)
            .await?
        };
        Ok(rows.into_iter().map(PgMessageRow::into_session).collect())
    }

    pub(super) async fn pg_get_all_group_messages_after_timestamp(
        &self,
        user_id: u32,
        after: i64,
        after_id: Option<u64>,
        limit: u32,
    ) -> Result<Vec<IdMessagePair>, DBError> {
        let rows = if after_id.is_some() {
            sqlx::query_as::<_, PgPeerMessageRow>(
                r#"
                SELECT m.group_id AS peer_id, m.id, m.sender_id, m.timestamp,
                       m.message_type, m.message, m.reply_to_message_id, m.mentions
                FROM ugroup_messages m
                JOIN group_members gm ON m.group_id = gm.group_id
                WHERE gm.user_id = $1
                  AND (m.timestamp > $2 OR (m.timestamp = $2 AND m.id > $3))
                ORDER BY m.timestamp ASC, m.id ASC
                LIMIT $4
                "#,
            )
            .bind(user_id as i32)
            .bind(after)
            .bind(pg_cursor_id(after_id))
            .bind(limit as i64)
            .fetch_all(&self.pool)
            .await?
        } else {
            sqlx::query_as::<_, PgPeerMessageRow>(
                r#"
                SELECT m.group_id AS peer_id, m.id, m.sender_id, m.timestamp,
                       m.message_type, m.message, m.reply_to_message_id, m.mentions
                FROM ugroup_messages m
                JOIN group_members gm ON m.group_id = gm.group_id
                WHERE gm.user_id = $1 AND m.timestamp > $2
                ORDER BY m.timestamp ASC, m.id ASC
                LIMIT $3
                "#,
            )
            .bind(user_id as i32)
            .bind(after)
            .bind(limit as i64)
            .fetch_all(&self.pool)
            .await?
        };
        Ok(rows.into_iter().map(PgPeerMessageRow::into_pair).collect())
    }

    pub(super) async fn pg_get_latest_timestamp_with_user(
        &self,
        user1_id: u32,
        user2_id: u32,
    ) -> Result<Option<i64>, DBError> {
        let ts: Option<i64> = sqlx::query_scalar(
            r#"
            SELECT MAX(timestamp)::bigint FROM messages
            WHERE (sender_id = $1 AND receiver_id = $2)
               OR (sender_id = $3 AND receiver_id = $4)
            "#,
        )
        .bind(user1_id as i32)
        .bind(user2_id as i32)
        .bind(user2_id as i32)
        .bind(user1_id as i32)
        .fetch_one(&self.pool)
        .await?;
        Ok(ts)
    }

    pub(super) async fn pg_get_latest_timestamps_of_all_private_chats(
        &self,
        user_id: u32,
    ) -> Result<HashMap<u32, i64>, DBError> {
        let rows: Vec<(i32, i64)> = sqlx::query_as(
            r#"
            SELECT CASE WHEN sender_id = $1 THEN receiver_id ELSE sender_id END AS peer_id,
                   MAX(timestamp)::bigint
            FROM messages
            WHERE sender_id = $2 OR receiver_id = $3
            GROUP BY CASE WHEN sender_id = $1 THEN receiver_id ELSE sender_id END
            "#,
        )
        .bind(user_id as i32)
        .bind(user_id as i32)
        .bind(user_id as i32)
        .fetch_all(&self.pool)
        .await?;
        Ok(rows.into_iter().map(|(pid, ts)| (pid as u32, ts)).collect())
    }

    pub(super) async fn pg_get_latest_timestamp_of_all_private_messages(
        &self,
        user_id: u32,
    ) -> Result<Option<i64>, DBError> {
        let ts: Option<i64> = sqlx::query_scalar(
            "SELECT MAX(timestamp)::bigint FROM messages WHERE sender_id = $1 OR receiver_id = $2",
        )
        .bind(user_id as i32)
        .bind(user_id as i32)
        .fetch_one(&self.pool)
        .await?;
        Ok(ts)
    }

    pub(super) async fn pg_get_private_messages_after_timestamp(
        &self,
        user1_id: u32,
        user2_id: u32,
        after: i64,
        after_id: Option<u64>,
        limit: u32,
    ) -> Result<Vec<SessionMessage>, DBError> {
        let rows = if after_id.is_some() {
            sqlx::query_as::<_, PgMessageRow>(
                r#"
                SELECT id, sender_id, timestamp, message_type, message, reply_to_message_id, mentions
                FROM messages
                WHERE ((sender_id = $1 AND receiver_id = $2) OR (sender_id = $3 AND receiver_id = $4))
                  AND (timestamp > $5 OR (timestamp = $5 AND id > $6))
                ORDER BY timestamp ASC, id ASC
                LIMIT $7
                "#,
            )
            .bind(user1_id as i32)
            .bind(user2_id as i32)
            .bind(user2_id as i32)
            .bind(user1_id as i32)
            .bind(after)
            .bind(pg_cursor_id(after_id))
            .bind(limit as i64)
            .fetch_all(&self.pool)
            .await?
        } else {
            sqlx::query_as::<_, PgMessageRow>(
                r#"
                SELECT id, sender_id, timestamp, message_type, message, reply_to_message_id, mentions
                FROM messages
                WHERE ((sender_id = $1 AND receiver_id = $2) OR (sender_id = $3 AND receiver_id = $4))
                  AND timestamp > $5
                ORDER BY timestamp ASC, id ASC
                LIMIT $6
                "#,
            )
            .bind(user1_id as i32)
            .bind(user2_id as i32)
            .bind(user2_id as i32)
            .bind(user1_id as i32)
            .bind(after)
            .bind(limit as i64)
            .fetch_all(&self.pool)
            .await?
        };
        Ok(rows.into_iter().map(PgMessageRow::into_session).collect())
    }

    pub(super) async fn pg_get_all_private_messages_after_timestamp(
        &self,
        user_id: u32,
        after: i64,
        after_id: Option<u64>,
        limit: u32,
    ) -> Result<Vec<IdMessagePair>, DBError> {
        let rows = if after_id.is_some() {
            sqlx::query_as::<_, PgPeerMessageRow>(
                r#"
                SELECT CASE WHEN sender_id = $1 THEN receiver_id ELSE sender_id END AS peer_id,
                       id, sender_id, timestamp, message_type, message,
                       reply_to_message_id, mentions
                FROM messages
                WHERE (sender_id = $2 OR receiver_id = $3)
                  AND (timestamp > $4 OR (timestamp = $4 AND id > $5))
                ORDER BY timestamp ASC, id ASC
                LIMIT $6
                "#,
            )
            .bind(user_id as i32)
            .bind(user_id as i32)
            .bind(user_id as i32)
            .bind(after)
            .bind(pg_cursor_id(after_id))
            .bind(limit as i64)
            .fetch_all(&self.pool)
            .await?
        } else {
            sqlx::query_as::<_, PgPeerMessageRow>(
                r#"
                SELECT CASE WHEN sender_id = $1 THEN receiver_id ELSE sender_id END AS peer_id,
                       id, sender_id, timestamp, message_type, message,
                       reply_to_message_id, mentions
                FROM messages
                WHERE (sender_id = $2 OR receiver_id = $3)
                  AND timestamp > $4
                ORDER BY timestamp ASC, id ASC
                LIMIT $5
                "#,
            )
            .bind(user_id as i32)
            .bind(user_id as i32)
            .bind(user_id as i32)
            .bind(after)
            .bind(limit as i64)
            .fetch_all(&self.pool)
            .await?
        };
        Ok(rows.into_iter().map(PgPeerMessageRow::into_pair).collect())
    }
}
