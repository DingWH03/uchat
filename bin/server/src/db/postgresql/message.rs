use super::PgSqlDB;
use crate::db::{MessageDB, error::DBError};
use anyhow::Result;
use async_trait::async_trait;
use chrono::Utc;
use std::collections::HashMap;
use uchat_model::{IdMessagePair, MessageChange, MessageMeta, MessageType, SessionMessage};

#[derive(sqlx::FromRow)]
struct PgMessageRow {
    id: i64,
    sender_id: i32,
    timestamp: i64,
    message_type: MessageType,
    message: String,
}

impl PgMessageRow {
    fn into_session(self) -> SessionMessage {
        SessionMessage {
            message_id: self.id as u64,
            sender_id: self.sender_id as u32,
            timestamp: self.timestamp,
            message_type: self.message_type,
            message: self.message,
        }
    }
}

#[derive(sqlx::FromRow)]
struct PgPeerMessageRow {
    peer_id: i32,
    id: i64,
    sender_id: i32,
    timestamp: i64,
    message_type: MessageType,
    message: String,
}

impl PgPeerMessageRow {
    fn into_pair(self) -> IdMessagePair {
        IdMessagePair {
            id: self.peer_id as u32,
            message: SessionMessage {
                message_id: self.id as u64,
                sender_id: self.sender_id as u32,
                timestamp: self.timestamp,
                message_type: self.message_type,
                message: self.message,
            },
        }
    }
}

fn pg_cursor_id(after_id: Option<u64>) -> i64 {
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

        let result: (i64,) = sqlx::query_as(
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

        Ok((now_ts, result.0 as u64))
    }

    async fn add_group_message(
        &self,
        group_id: u32,
        sender: u32,
        message_type: MessageType,
        message: &str,
    ) -> Result<(i64, u64), DBError> {
        let timestamp = Utc::now().timestamp_millis();

        let result: (i64,) = sqlx::query_as(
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

        Ok((timestamp, result.0 as u64))
    }

    async fn get_messages(
        &self,
        sender: u32,
        receiver: u32,
        offset: u32,
    ) -> Result<Vec<SessionMessage>, DBError> {
        let limit = 30;
        let offset_rows = offset * limit;

        let rows = sqlx::query!(
            r#"
            SELECT
                id,
                sender_id,
                timestamp,
                message_type as "message_type: MessageType",
                message
            FROM messages
            WHERE
                (sender_id = $1 AND receiver_id = $2)
                OR
                (sender_id = $3 AND receiver_id = $4)
            ORDER BY timestamp ASC
            LIMIT $5
            OFFSET $6
            "#,
            sender as i32,
            receiver as i32,
            receiver as i32,
            sender as i32,
            limit as i64,
            offset_rows as i64
        )
        .fetch_all(&self.pool)
        .await?;

        Ok(rows
            .into_iter()
            .map(|r| SessionMessage {
                message_id: r.id as u64,
                sender_id: r.sender_id as u32,
                timestamp: r.timestamp,
                message_type: r.message_type,
                message: r.message,
            })
            .collect())
    }

    async fn get_group_messages(
        &self,
        group_id: u32,
        offset: u32,
    ) -> Result<Vec<SessionMessage>, DBError> {
        let limit = 30;
        let offset_rows = offset * limit;

        let rows = sqlx::query!(
            r#"
            SELECT
                id,
                sender_id,
                timestamp,
                message_type as "message_type: MessageType",
                message
            FROM ugroup_messages
            WHERE group_id = $1
            ORDER BY timestamp ASC
            LIMIT $2
            OFFSET $3
            "#,
            group_id as i32,
            limit as i64,
            offset_rows as i64
        )
        .fetch_all(&self.pool)
        .await?;

        Ok(rows
            .into_iter()
            .map(|r| SessionMessage {
                message_id: r.id as u64,
                sender_id: r.sender_id as u32,
                timestamp: r.timestamp,
                message_type: r.message_type,
                message: r.message,
            })
            .collect())
    }

    async fn get_latest_timestamp_of_group(&self, group_id: u32) -> Result<Option<i64>, DBError> {
        let ts: Option<i64> = sqlx::query_scalar!(
            r#"
            SELECT timestamp
            FROM ugroup_messages
            WHERE group_id = $1
            ORDER BY timestamp DESC
            LIMIT 1
            "#,
            group_id as i32
        )
        .fetch_optional(&self.pool)
        .await?;

        Ok(ts)
    }

    async fn get_latest_timestamps_of_all_groups(
        &self,
        user_id: u32,
    ) -> Result<HashMap<u32, i64>, DBError> {
        let result = sqlx::query!(
            r#"
            SELECT
                m.group_id,
                MAX(m.timestamp) as "timestamp"
            FROM ugroup_messages m
            JOIN group_members um ON um.group_id = m.group_id
            WHERE um.user_id = $1
            GROUP BY m.group_id
            "#,
            user_id as i32
        )
        .fetch_all(&self.pool)
        .await?;

        Ok(result
            .into_iter()
            .filter_map(|row| row.timestamp.map(|ts| (row.group_id as u32, ts)))
            .collect())
    }

    async fn get_latest_timestamp_of_all_group_messages(
        &self,
        user_id: u32,
    ) -> Result<Option<i64>, DBError> {
        let ts = sqlx::query_scalar!(
            r#"
            SELECT MAX(m.timestamp)
            FROM ugroup_messages m
            JOIN group_members gm ON m.group_id = gm.group_id
            WHERE gm.user_id = $1
            "#,
            user_id as i32
        )
        .fetch_optional(&self.pool)
        .await?
        .flatten();

        Ok(ts)
    }

    async fn get_group_messages_after_timestamp(
        &self,
        group_id: u32,
        after: i64,
        after_id: Option<u64>,
        limit: u32,
    ) -> Result<Vec<SessionMessage>, DBError> {
        let rows = if after_id.is_some() {
            sqlx::query_as::<_, PgMessageRow>(
                r#"
                SELECT id, sender_id, timestamp, message_type, message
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
                SELECT id, sender_id, timestamp, message_type, message
                FROM ugroup_messages
                WHERE group_id = $1
                  AND timestamp > $2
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

    async fn get_all_group_messages_after_timestamp(
        &self,
        user_id: u32,
        after: i64,
        after_id: Option<u64>,
        limit: u32,
    ) -> Result<Vec<IdMessagePair>, DBError> {
        let rows = if after_id.is_some() {
            sqlx::query_as::<_, PgPeerMessageRow>(
                r#"
                SELECT
                    m.group_id AS peer_id,
                    m.id,
                    m.sender_id,
                    m.timestamp,
                    m.message_type,
                    m.message
                FROM ugroup_messages m
                JOIN group_members um ON m.group_id = um.group_id
                WHERE um.user_id = $1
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
                SELECT
                    m.group_id AS peer_id,
                    m.id,
                    m.sender_id,
                    m.timestamp,
                    m.message_type,
                    m.message
                FROM ugroup_messages m
                JOIN group_members um ON m.group_id = um.group_id
                WHERE um.user_id = $1
                  AND m.timestamp > $2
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

    async fn get_latest_timestamp_with_user(
        &self,
        user1_id: u32,
        user2_id: u32,
    ) -> Result<Option<i64>, DBError> {
        let ts = sqlx::query_scalar!(
            r#"
            SELECT MAX(timestamp)
            FROM messages
            WHERE (sender_id = $1 AND receiver_id = $2)
               OR (sender_id = $3 AND receiver_id = $4)
            "#,
            user1_id as i32,
            user2_id as i32,
            user2_id as i32,
            user1_id as i32
        )
        .fetch_optional(&self.pool)
        .await?
        .flatten();

        Ok(ts)
    }

    async fn get_latest_timestamps_of_all_private_chats(
        &self,
        user_id: u32,
    ) -> Result<HashMap<u32, i64>, DBError> {
        let rows = sqlx::query!(
            r#"
            SELECT
                CASE
                    WHEN sender_id = $1 THEN receiver_id
                    ELSE sender_id
                END as "peer_id!",
                MAX(timestamp) as "timestamp"
            FROM messages
            WHERE sender_id = $2 OR receiver_id = $3
            GROUP BY CASE
                WHEN sender_id = $1 THEN receiver_id
                ELSE sender_id
            END
            "#,
            user_id as i32,
            user_id as i32,
            user_id as i32
        )
        .fetch_all(&self.pool)
        .await?;

        Ok(rows
            .into_iter()
            .filter_map(|row| row.timestamp.map(|ts| (row.peer_id as u32, ts)))
            .collect())
    }

    async fn get_latest_timestamp_of_all_private_messages(
        &self,
        user_id: u32,
    ) -> Result<Option<i64>, DBError> {
        let ts = sqlx::query_scalar!(
            r#"
            SELECT MAX(timestamp)
            FROM messages
            WHERE sender_id = $1 OR receiver_id = $2
            "#,
            user_id as i32,
            user_id as i32
        )
        .fetch_optional(&self.pool)
        .await?
        .flatten();

        Ok(ts)
    }

    async fn get_private_messages_after_timestamp(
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
                SELECT id, sender_id, timestamp, message_type, message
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
                SELECT id, sender_id, timestamp, message_type, message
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

    async fn get_all_private_messages_after_timestamp(
        &self,
        user_id: u32,
        after: i64,
        after_id: Option<u64>,
        limit: u32,
    ) -> Result<Vec<IdMessagePair>, DBError> {
        let rows = if after_id.is_some() {
            sqlx::query_as::<_, PgPeerMessageRow>(
                r#"
                SELECT
                    CASE
                        WHEN sender_id = $1 THEN receiver_id
                        ELSE sender_id
                    END AS peer_id,
                    id,
                    sender_id,
                    timestamp,
                    message_type,
                    message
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
                SELECT
                    CASE
                        WHEN sender_id = $1 THEN receiver_id
                        ELSE sender_id
                    END AS peer_id,
                    id,
                    sender_id,
                    timestamp,
                    message_type,
                    message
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

    async fn mark_conversation_read(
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
    async fn get_conversation_read(
        &self,
        user_id: u32,
        peer_id: u32,
        is_group: bool,
    ) -> Result<Option<uchat_model::ConversationReadCursor>, DBError> {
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
        use sqlx::Row;
        Ok(row.map(|r| uchat_model::ConversationReadCursor {
            peer_id: r.get::<i32, _>(0) as u32,
            is_group: r.get::<bool, _>(1),
            last_read_message_id: r.get::<i64, _>(2) as u64,
            last_read_timestamp: r.get::<i64, _>(3),
        }))
    }

    async fn get_message_meta(
        &self,
        message_id: u64,
        is_group: bool,
    ) -> Result<Option<MessageMeta>, DBError> {
        use sqlx::Row;
        if is_group {
            let row = sqlx::query(
                "SELECT id, sender_id, group_id, message_type::text, timestamp
                 FROM ugroup_messages WHERE id = $1",
            )
            .bind(message_id as i64)
            .fetch_optional(&self.pool)
            .await?;
            Ok(row.map(|r| {
                let type_str: String = r.get(3);
                MessageMeta {
                    message_id: r.get::<i64, _>(0) as u64,
                    sender_id: r.get::<i32, _>(1) as u32,
                    peer_id: r.get::<i32, _>(2) as u32,
                    message_type: type_str.parse().unwrap_or(MessageType::Text),
                    timestamp: r.get::<i64, _>(4),
                }
            }))
        } else {
            let row = sqlx::query(
                "SELECT id, sender_id, receiver_id, message_type::text, timestamp
                 FROM messages WHERE id = $1",
            )
            .bind(message_id as i64)
            .fetch_optional(&self.pool)
            .await?;
            Ok(row.map(|r| {
                let type_str: String = r.get(3);
                MessageMeta {
                    message_id: r.get::<i64, _>(0) as u64,
                    sender_id: r.get::<i32, _>(1) as u32,
                    peer_id: r.get::<i32, _>(2) as u32,
                    message_type: type_str.parse().unwrap_or(MessageType::Text),
                    timestamp: r.get::<i64, _>(4),
                }
            }))
        }
    }

    async fn update_message_content(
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

    async fn add_message_idempotent(
        &self,
        sender: u32,
        receiver: u32,
        message_type: MessageType,
        message: &str,
        client_id: u64,
    ) -> Result<(i64, u64, bool), DBError> {
        let mut tx = self.pool.begin().await?;
        let existing: Option<(i64, i64)> = sqlx::query_as(
            "SELECT message_id, timestamp FROM message_idempotency
             WHERE sender_id = $1 AND client_id = $2",
        )
        .bind(sender as i32)
        .bind(client_id as i64)
        .fetch_optional(&mut *tx)
        .await?;
        if let Some((message_id, timestamp)) = existing {
            tx.commit().await?;
            return Ok((timestamp, message_id as u64, false));
        }
        let now_ts = Utc::now().timestamp_millis();
        let (message_id,): (i64,) = sqlx::query_as(
            "INSERT INTO messages
                (sender_id, receiver_id, message_type, message, timestamp, updated_at)
             VALUES ($1, $2, $3::message_type, $4, $5, $5)
             RETURNING id",
        )
        .bind(sender as i32)
        .bind(receiver as i32)
        .bind(message_type.to_string())
        .bind(message)
        .bind(now_ts)
        .fetch_one(&mut *tx)
        .await?;
        let inserted = sqlx::query(
            "INSERT INTO message_idempotency
                (sender_id, client_id, is_group, message_id, timestamp)
             VALUES ($1, $2, FALSE, $3, $4)
             ON CONFLICT (sender_id, client_id) DO NOTHING",
        )
        .bind(sender as i32)
        .bind(client_id as i64)
        .bind(message_id)
        .bind(now_ts)
        .execute(&mut *tx)
        .await?;
        if inserted.rows_affected() == 0 {
            // 并发重复提交：回滚本次消息插入，返回先提交事务的结果。
            tx.rollback().await?;
            let existing: Option<(i64, i64)> = sqlx::query_as(
                "SELECT message_id, timestamp FROM message_idempotency
                 WHERE sender_id = $1 AND client_id = $2",
            )
            .bind(sender as i32)
            .bind(client_id as i64)
            .fetch_optional(&self.pool)
            .await?;
            let (message_id, timestamp) = existing.ok_or(DBError::NotFound)?;
            return Ok((timestamp, message_id as u64, false));
        }
        tx.commit().await?;
        Ok((now_ts, message_id as u64, true))
    }

    async fn add_group_message_idempotent(
        &self,
        group_id: u32,
        sender: u32,
        message_type: MessageType,
        message: &str,
        client_id: u64,
    ) -> Result<(i64, u64, bool), DBError> {
        let mut tx = self.pool.begin().await?;
        let existing: Option<(i64, i64)> = sqlx::query_as(
            "SELECT message_id, timestamp FROM message_idempotency
             WHERE sender_id = $1 AND client_id = $2",
        )
        .bind(sender as i32)
        .bind(client_id as i64)
        .fetch_optional(&mut *tx)
        .await?;
        if let Some((message_id, timestamp)) = existing {
            tx.commit().await?;
            return Ok((timestamp, message_id as u64, false));
        }
        let now_ts = Utc::now().timestamp_millis();
        let (message_id,): (i64,) = sqlx::query_as(
            "INSERT INTO ugroup_messages
                (group_id, sender_id, message_type, message, timestamp, updated_at)
             VALUES ($1, $2, $3::message_type, $4, $5, $5)
             RETURNING id",
        )
        .bind(group_id as i32)
        .bind(sender as i32)
        .bind(message_type.to_string())
        .bind(message)
        .bind(now_ts)
        .fetch_one(&mut *tx)
        .await?;
        let inserted = sqlx::query(
            "INSERT INTO message_idempotency
                (sender_id, client_id, is_group, message_id, timestamp)
             VALUES ($1, $2, TRUE, $3, $4)
             ON CONFLICT (sender_id, client_id) DO NOTHING",
        )
        .bind(sender as i32)
        .bind(client_id as i64)
        .bind(message_id)
        .bind(now_ts)
        .execute(&mut *tx)
        .await?;
        if inserted.rows_affected() == 0 {
            tx.rollback().await?;
            let existing: Option<(i64, i64)> = sqlx::query_as(
                "SELECT message_id, timestamp FROM message_idempotency
                 WHERE sender_id = $1 AND client_id = $2",
            )
            .bind(sender as i32)
            .bind(client_id as i64)
            .fetch_optional(&self.pool)
            .await?;
            let (message_id, timestamp) = existing.ok_or(DBError::NotFound)?;
            return Ok((timestamp, message_id as u64, false));
        }
        tx.commit().await?;
        Ok((now_ts, message_id as u64, true))
    }

    async fn get_message_changes(
        &self,
        user_id: u32,
        since: i64,
        after_id: u64,
        after_group: bool,
        limit: u32,
    ) -> Result<Vec<MessageChange>, DBError> {
        use sqlx::Row;
        let rows = sqlx::query(
            "WITH changes AS (
                SELECT
                    CASE WHEN m.sender_id = $1 THEN m.receiver_id ELSE m.sender_id END AS peer_id,
                    FALSE AS is_group,
                    m.updated_at,
                    m.id,
                    m.sender_id,
                    m.message_type::text AS message_type,
                    m.message,
                    m.timestamp
                FROM messages m
                WHERE (m.sender_id = $1 OR m.receiver_id = $1)
                UNION ALL
                SELECT
                    gm.group_id AS peer_id,
                    TRUE AS is_group,
                    gm.updated_at,
                    gm.id,
                    gm.sender_id,
                    gm.message_type::text AS message_type,
                    gm.message,
                    gm.timestamp
                FROM ugroup_messages gm
                JOIN group_members memb ON memb.group_id = gm.group_id AND memb.user_id = $1
             )
             SELECT peer_id, is_group, updated_at, id, sender_id, message_type, message, timestamp
             FROM changes
             WHERE (updated_at, id, is_group) > ($2, $3, $4)
             ORDER BY updated_at ASC, id ASC, is_group ASC
             LIMIT $5",
        )
        .bind(user_id as i32)
        .bind(since)
        .bind(after_id as i64)
        .bind(after_group)
        .bind(limit as i64)
        .fetch_all(&self.pool)
        .await?;
        Ok(rows
            .into_iter()
            .map(|r| {
                let type_str: String = r.get(5);
                MessageChange {
                    peer_id: r.get::<i32, _>(0) as u32,
                    is_group: r.get::<bool, _>(1),
                    updated_at: r.get::<i64, _>(2),
                    message: SessionMessage {
                        message_id: r.get::<i64, _>(3) as u64,
                        sender_id: r.get::<i32, _>(4) as u32,
                        message_type: type_str.parse().unwrap_or(MessageType::Text),
                        message: r.get::<String, _>(6),
                        timestamp: r.get::<i64, _>(7),
                    },
                }
            })
            .collect())
    }
}
