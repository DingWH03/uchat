use super::MysqlDB;
use crate::db::error::DBError;
use crate::db::{PushDB, PushOutboxEntry};
use anyhow::Result;
use async_trait::async_trait;
use sqlx::Row;

#[async_trait]
impl PushDB for MysqlDB {
    async fn register_push_token(
        &self,
        user_id: u32,
        token: &str,
        platform: &str,
        provider: &str,
    ) -> Result<(), DBError> {
        sqlx::query(
            "INSERT INTO push_tokens (user_id, token, platform, provider)
             VALUES (?, ?, ?, ?)
             ON DUPLICATE KEY UPDATE platform = VALUES(platform), provider = VALUES(provider), updated_at = CURRENT_TIMESTAMP(3)",
        )
        .bind(user_id)
        .bind(token)
        .bind(platform)
        .bind(provider)
        .execute(&self.pool)
        .await?;
        Ok(())
    }

    async fn delete_push_token(&self, user_id: u32, token: &str) -> Result<(), DBError> {
        sqlx::query("DELETE FROM push_tokens WHERE user_id = ? AND token = ?")
            .bind(user_id)
            .bind(token)
            .execute(&self.pool)
            .await?;
        Ok(())
    }

    async fn list_push_tokens(&self, user_id: u32, provider: &str) -> Result<Vec<String>, DBError> {
        let rows: Vec<(String,)> =
            sqlx::query_as("SELECT token FROM push_tokens WHERE user_id = ? AND provider = ?")
                .bind(user_id)
                .bind(provider)
                .fetch_all(&self.pool)
                .await?;
        Ok(rows.into_iter().map(|r| r.0).collect())
    }

    async fn enqueue_push(&self, user_id: u32, payload: &str, now: i64) -> Result<(), DBError> {
        sqlx::query(
            "INSERT INTO push_outbox (user_id, payload, next_attempt_at)
             VALUES (?, ?, ?)",
        )
        .bind(user_id)
        .bind(payload)
        .bind(now)
        .execute(&self.pool)
        .await?;
        Ok(())
    }

    async fn list_due_pushes(&self, now: i64, limit: u32) -> Result<Vec<PushOutboxEntry>, DBError> {
        let rows = sqlx::query(
            "SELECT id, user_id, payload, attempts FROM push_outbox
             WHERE next_attempt_at <= ?
             ORDER BY next_attempt_at ASC, id ASC
             LIMIT ?",
        )
        .bind(now)
        .bind(limit)
        .fetch_all(&self.pool)
        .await?;
        Ok(rows
            .into_iter()
            .map(|r| PushOutboxEntry {
                id: r.get::<u64, _>(0),
                user_id: r.get::<u32, _>(1),
                payload: r.get::<String, _>(2),
                attempts: r.get::<i32, _>(3) as u32,
            })
            .collect())
    }

    async fn mark_push_delivered(&self, id: u64) -> Result<(), DBError> {
        sqlx::query("DELETE FROM push_outbox WHERE id = ?")
            .bind(id)
            .execute(&self.pool)
            .await?;
        Ok(())
    }

    async fn mark_push_failed(
        &self,
        id: u64,
        attempts: u32,
        next_attempt_at: i64,
        last_error: &str,
    ) -> Result<(), DBError> {
        sqlx::query(
            "UPDATE push_outbox
             SET attempts = ?, next_attempt_at = ?, last_error = ?
             WHERE id = ?",
        )
        .bind(attempts)
        .bind(next_attempt_at)
        .bind(last_error)
        .bind(id)
        .execute(&self.pool)
        .await?;
        Ok(())
    }

    async fn delete_push_entry(&self, id: u64) -> Result<(), DBError> {
        self.mark_push_delivered(id).await
    }
}
