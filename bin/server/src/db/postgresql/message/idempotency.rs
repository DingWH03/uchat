use super::super::PgSqlDB;
use super::mentions_to_i32;
use crate::db::error::DBError;
use chrono::Utc;
use uchat_model::MessageType;

impl PgSqlDB {
    async fn pg_lookup_idempotent(
        &self,
        sender: u32,
        client_id: u64,
    ) -> Result<Option<(i64, i64)>, DBError> {
        let row: Option<(i64, i64)> = sqlx::query_as(
            "SELECT message_id, timestamp FROM message_idempotency
             WHERE sender_id = $1 AND client_id = $2",
        )
        .bind(sender as i32)
        .bind(client_id as i64)
        .fetch_optional(&self.pool)
        .await?;
        Ok(row)
    }

    pub(super) async fn pg_add_message_idempotent(
        &self,
        sender: u32,
        receiver: u32,
        message_type: MessageType,
        message: &str,
        client_id: u64,
        reply_to_message_id: Option<u64>,
        mentions: &[u32],
    ) -> Result<(i64, u64, bool), DBError> {
        let mut tx = self.pool.begin().await?;
        if let Some((message_id, timestamp)) = self.pg_lookup_idempotent(sender, client_id).await? {
            tx.commit().await?;
            return Ok((timestamp, message_id as u64, false));
        }
        let now_ts = Utc::now().timestamp_millis();
        let reply_id = reply_to_message_id.and_then(|v| i64::try_from(v).ok());
        let mention_ids = mentions_to_i32(mentions);
        let (message_id,): (i64,) = sqlx::query_as(
            "INSERT INTO messages
                (sender_id, receiver_id, message_type, message, timestamp, updated_at,
                 reply_to_message_id, mentions)
             VALUES ($1, $2, $3::message_type, $4, $5, $5, $6, $7)
             RETURNING id",
        )
        .bind(sender as i32)
        .bind(receiver as i32)
        .bind(message_type.to_string())
        .bind(message)
        .bind(now_ts)
        .bind(reply_id)
        .bind(mention_ids)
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
            tx.rollback().await?;
            let existing = self.pg_lookup_idempotent(sender, client_id).await?;
            let (message_id, timestamp) = existing.ok_or(DBError::NotFound)?;
            return Ok((timestamp, message_id as u64, false));
        }
        tx.commit().await?;
        Ok((now_ts, message_id as u64, true))
    }

    pub(super) async fn pg_add_group_message_idempotent(
        &self,
        group_id: u32,
        sender: u32,
        message_type: MessageType,
        message: &str,
        client_id: u64,
        reply_to_message_id: Option<u64>,
        mentions: &[u32],
    ) -> Result<(i64, u64, bool), DBError> {
        let mut tx = self.pool.begin().await?;
        if let Some((message_id, timestamp)) = self.pg_lookup_idempotent(sender, client_id).await? {
            tx.commit().await?;
            return Ok((timestamp, message_id as u64, false));
        }
        let now_ts = Utc::now().timestamp_millis();
        let reply_id = reply_to_message_id.and_then(|v| i64::try_from(v).ok());
        let mention_ids = mentions_to_i32(mentions);
        let (message_id,): (i64,) = sqlx::query_as(
            "INSERT INTO ugroup_messages
                (group_id, sender_id, message_type, message, timestamp, updated_at,
                 reply_to_message_id, mentions)
             VALUES ($1, $2, $3::message_type, $4, $5, $5, $6, $7)
             RETURNING id",
        )
        .bind(group_id as i32)
        .bind(sender as i32)
        .bind(message_type.to_string())
        .bind(message)
        .bind(now_ts)
        .bind(reply_id)
        .bind(mention_ids)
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
            let existing = self.pg_lookup_idempotent(sender, client_id).await?;
            let (message_id, timestamp) = existing.ok_or(DBError::NotFound)?;
            return Ok((timestamp, message_id as u64, false));
        }
        tx.commit().await?;
        Ok((now_ts, message_id as u64, true))
    }
}
