use super::PgSqlDB;
use crate::db::error::DBError;
use crate::db::{PushDB, PushOutboxEntry};
use anyhow::Result;
use async_trait::async_trait;
use sqlx::Row;

#[async_trait]
impl PushDB for PgSqlDB {
    async fn register_push_token(
        &self,
        user_id: u32,
        token: &str,
        platform: &str,
        provider: &str,
    ) -> Result<(), DBError> {
        sqlx::query(
            "INSERT INTO push_tokens (user_id, token, platform, provider)
             VALUES ($1, $2, $3, $4)
             ON CONFLICT (user_id, token) DO UPDATE SET
               platform = EXCLUDED.platform,
               provider = EXCLUDED.provider,
               updated_at = CURRENT_TIMESTAMP",
        )
        .bind(user_id as i32)
        .bind(token)
        .bind(platform)
        .bind(provider)
        .execute(&self.pool)
        .await?;
        Ok(())
    }

    async fn delete_push_token(&self, user_id: u32, token: &str) -> Result<(), DBError> {
        sqlx::query("DELETE FROM push_tokens WHERE user_id = $1 AND token = $2")
            .bind(user_id as i32)
            .bind(token)
            .execute(&self.pool)
            .await?;
        Ok(())
    }

    async fn list_push_tokens(&self, user_id: u32, provider: &str) -> Result<Vec<String>, DBError> {
        let rows: Vec<(String,)> =
            sqlx::query_as("SELECT token FROM push_tokens WHERE user_id = $1 AND provider = $2")
                .bind(user_id as i32)
                .bind(provider)
                .fetch_all(&self.pool)
                .await?;
        Ok(rows.into_iter().map(|r| r.0).collect())
    }

    async fn enqueue_push(&self, user_id: u32, payload: &str, now: i64) -> Result<(), DBError> {
        sqlx::query(
            "INSERT INTO push_outbox (user_id, payload, next_attempt_at)
             VALUES ($1, $2, $3)",
        )
        .bind(user_id as i32)
        .bind(payload)
        .bind(now)
        .execute(&self.pool)
        .await?;
        Ok(())
    }

    async fn list_due_pushes(&self, now: i64, limit: u32) -> Result<Vec<PushOutboxEntry>, DBError> {
        let rows = sqlx::query(
            "SELECT id, user_id, payload, attempts FROM push_outbox
             WHERE next_attempt_at <= $1
               AND (locked_until IS NULL OR locked_until <= $1)
             ORDER BY next_attempt_at ASC, id ASC
             LIMIT $2",
        )
        .bind(now)
        .bind(limit as i64)
        .fetch_all(&self.pool)
        .await?;
        Ok(rows
            .into_iter()
            .map(|r| PushOutboxEntry {
                id: r.get::<i64, _>(0) as u64,
                user_id: r.get::<i32, _>(1) as u32,
                payload: r.get::<String, _>(2),
                attempts: r.get::<i32, _>(3) as u32,
            })
            .collect())
    }

    async fn claim_due_pushes(
        &self,
        worker_id: &str,
        now: i64,
        lease_until: i64,
        limit: u32,
    ) -> Result<Vec<PushOutboxEntry>, DBError> {
        // 单条语句原子领取：FOR UPDATE SKIP LOCKED 避免多实例重复消费；
        // locked_until <= now 的租约视为过期，可被其他实例回收。
        let rows = sqlx::query(
            "WITH due AS (
                 SELECT id FROM push_outbox
                 WHERE next_attempt_at <= $1
                   AND (locked_until IS NULL OR locked_until <= $1)
                 ORDER BY next_attempt_at ASC, id ASC
                 LIMIT $4
                 FOR UPDATE SKIP LOCKED
             )
             UPDATE push_outbox p
             SET locked_by = $2, locked_until = $3
             FROM due
             WHERE p.id = due.id
             RETURNING p.id, p.user_id, p.payload, p.attempts",
        )
        .bind(now)
        .bind(worker_id)
        .bind(lease_until)
        .bind(limit as i64)
        .fetch_all(&self.pool)
        .await?;
        Ok(rows
            .into_iter()
            .map(|r| PushOutboxEntry {
                id: r.get::<i64, _>(0) as u64,
                user_id: r.get::<i32, _>(1) as u32,
                payload: r.get::<String, _>(2),
                attempts: r.get::<i32, _>(3) as u32,
            })
            .collect())
    }

    async fn count_pending_pushes(&self, now: i64) -> Result<u64, DBError> {
        let count: i64 =
            sqlx::query_scalar("SELECT COUNT(*) FROM push_outbox WHERE next_attempt_at <= $1")
                .bind(now)
                .fetch_one(&self.pool)
                .await?;
        Ok(count.max(0) as u64)
    }

    async fn mark_push_delivered(&self, id: u64) -> Result<(), DBError> {
        sqlx::query("DELETE FROM push_outbox WHERE id = $1")
            .bind(id as i64)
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
             SET attempts = $1, next_attempt_at = $2, last_error = $3,
                 locked_by = NULL, locked_until = NULL
             WHERE id = $4",
        )
        .bind(attempts as i32)
        .bind(next_attempt_at)
        .bind(last_error)
        .bind(id as i64)
        .execute(&self.pool)
        .await?;
        Ok(())
    }

    async fn delete_push_entry(&self, id: u64) -> Result<(), DBError> {
        self.mark_push_delivered(id).await
    }

    async fn dead_letter_push(
        &self,
        entry: &PushOutboxEntry,
        last_error: &str,
        failed_at: i64,
    ) -> Result<(), DBError> {
        let mut tx = self.pool.begin().await?;
        sqlx::query(
            "INSERT INTO push_dead_letters
                (original_id, user_id, payload, attempts, last_error, failed_at)
             VALUES ($1, $2, $3, $4, $5, $6)",
        )
        .bind(entry.id as i64)
        .bind(entry.user_id as i32)
        .bind(&entry.payload)
        .bind(entry.attempts as i32)
        .bind(last_error)
        .bind(failed_at)
        .execute(&mut *tx)
        .await?;
        sqlx::query("DELETE FROM push_outbox WHERE id = $1")
            .bind(entry.id as i64)
            .execute(&mut *tx)
            .await?;
        tx.commit().await?;
        Ok(())
    }

    async fn count_dead_letter_pushes(&self) -> Result<u64, DBError> {
        let count: i64 = sqlx::query_scalar("SELECT COUNT(*) FROM push_dead_letters")
            .fetch_one(&self.pool)
            .await?;
        Ok(count.max(0) as u64)
    }
}
