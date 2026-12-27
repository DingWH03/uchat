use super::PgSqlDB;
use crate::db::{MessageDB, error::DBError};
use anyhow::Result;
use async_trait::async_trait;
use chrono::Utc;
use std::collections::HashMap;
use uchat_model::{IdMessagePair, MessageType, SessionMessage};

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

        let result = sqlx::query!(
            r#"
            INSERT INTO messages (sender_id, receiver_id, message_type, message, timestamp)
            VALUES ($1, $2, $3, $4, $5)
            RETURNING id
            "#,
            sender as i32,
            receiver as i32,
            message_type as MessageType,
            message,
            now_ts
        )
        .fetch_one(&self.pool)
        .await?;

        Ok((now_ts, result.id as u64))
    }

    async fn add_group_message(
        &self,
        group_id: u32,
        sender: u32,
        message: &str,
    ) -> Result<(i64, u64), DBError> {
        let timestamp = Utc::now().timestamp_millis();

        let result = sqlx::query!(
            r#"
            INSERT INTO ugroup_messages (group_id, sender_id, message, timestamp)
            VALUES ($1, $2, $3, $4)
            RETURNING id
            "#,
            group_id as i32,
            sender as i32,
            message,
            timestamp
        )
        .fetch_one(&self.pool)
        .await?;

        Ok((timestamp, result.id as u64))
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
        limit: u32,
    ) -> Result<Vec<SessionMessage>, DBError> {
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
            AND timestamp > $2
            ORDER BY timestamp ASC
            LIMIT $3
            "#,
            group_id as i32,
            after,
            limit as i64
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

    async fn get_all_group_messages_after_timestamp(
        &self,
        user_id: u32,
        after: i64,
        limit: u32,
    ) -> Result<Vec<IdMessagePair>, DBError> {
        let rows = sqlx::query!(
            r#"
            SELECT
                m.id,
                m.group_id,
                m.sender_id,
                m.timestamp,
                m.message_type as "message_type: MessageType",
                m.message
            FROM ugroup_messages m
            JOIN group_members um ON m.group_id = um.group_id
            WHERE um.user_id = $1
            AND m.timestamp > $2
            ORDER BY m.timestamp ASC
            LIMIT $3
            "#,
            user_id as i32,
            after,
            limit as i64
        )
        .fetch_all(&self.pool)
        .await?;

        Ok(rows
            .into_iter()
            .map(|r| IdMessagePair {
                id: r.group_id as u32,
                message: SessionMessage {
                    message_id: r.id as u64,
                    sender_id: r.sender_id as u32,
                    timestamp: r.timestamp,
                    message_type: r.message_type,
                    message: r.message,
                },
            })
            .collect())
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
        limit: u32,
    ) -> Result<Vec<SessionMessage>, DBError> {
        let rows = sqlx::query!(
            r#"
            SELECT
                id,
                sender_id,
                timestamp,
                message_type as "message_type: MessageType",
                message
            FROM messages
            WHERE ((sender_id = $1 AND receiver_id = $2) OR (sender_id = $3 AND receiver_id = $4))
              AND timestamp > $5
            ORDER BY timestamp ASC
            LIMIT $6
            "#,
            user1_id as i32,
            user2_id as i32,
            user2_id as i32,
            user1_id as i32,
            after,
            limit as i64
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

    async fn get_all_private_messages_after_timestamp(
        &self,
        user_id: u32,
        after: i64,
        limit: u32,
    ) -> Result<Vec<IdMessagePair>, DBError> {
        let rows = sqlx::query!(
            r#"
            SELECT
                CASE
                    WHEN sender_id = $1 THEN receiver_id
                    ELSE sender_id
                END as "peer_id!",
                id as "id!",
                sender_id as "sender_id!",
                timestamp as "timestamp!",
                message_type as "message_type: MessageType",
                message as "message!"
            FROM messages
            WHERE (sender_id = $2 OR receiver_id = $3) AND timestamp > $4
            ORDER BY timestamp ASC
            LIMIT $5
            "#,
            user_id as i32,
            user_id as i32,
            user_id as i32,
            after,
            limit as i64
        )
        .fetch_all(&self.pool)
        .await?;

        Ok(rows
            .into_iter()
            .map(|r| IdMessagePair {
                id: r.peer_id as u32,
                message: SessionMessage {
                    message_id: r.id as u64,
                    sender_id: r.sender_id as u32,
                    timestamp: r.timestamp,
                    message_type: r.message_type,
                    message: r.message,
                },
            })
            .collect())
    }
}
