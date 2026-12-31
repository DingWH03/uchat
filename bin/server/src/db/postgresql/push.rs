use super::PgSqlDB;
use crate::db::error::DBError;
use crate::db::{PushDB, PushOutboxEntry};
use anyhow::Result;
use async_trait::async_trait;
use sqlx::Row;
use uchat_model::{ConversationMuteInfo, NotificationSettings};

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

    async fn get_notification_settings(
        &self,
        user_id: u32,
    ) -> Result<NotificationSettings, DBError> {
        let row: Option<(bool, Option<i64>, bool, bool, Option<i32>, Option<i32>, i32)> =
            sqlx::query_as(
                "SELECT push_enabled, dnd_until, notify_private, notify_group,
                        quiet_start_minute, quiet_end_minute, timezone_offset_minutes
                 FROM user_notification_settings WHERE user_id = $1",
            )
            .bind(user_id as i32)
            .fetch_optional(&self.pool)
            .await?;
        Ok(match row {
            Some((
                push_enabled,
                dnd_until,
                notify_private,
                notify_group,
                quiet_start_minute,
                quiet_end_minute,
                timezone_offset_minutes,
            )) => NotificationSettings {
                push_enabled,
                dnd_until,
                notify_private,
                notify_group,
                quiet_start_minute: quiet_start_minute.and_then(|v| u32::try_from(v).ok()),
                quiet_end_minute: quiet_end_minute.and_then(|v| u32::try_from(v).ok()),
                timezone_offset_minutes,
            },
            None => NotificationSettings::default(),
        })
    }

    async fn update_notification_settings(
        &self,
        user_id: u32,
        settings: &NotificationSettings,
    ) -> Result<NotificationSettings, DBError> {
        sqlx::query(
            "INSERT INTO user_notification_settings
                (user_id, push_enabled, dnd_until, notify_private, notify_group,
                 quiet_start_minute, quiet_end_minute, timezone_offset_minutes, updated_at)
             VALUES ($1, $2, $3, $4, $5, $6, $7, $8, CURRENT_TIMESTAMP)
             ON CONFLICT (user_id) DO UPDATE SET
                push_enabled = EXCLUDED.push_enabled,
                dnd_until = EXCLUDED.dnd_until,
                notify_private = EXCLUDED.notify_private,
                notify_group = EXCLUDED.notify_group,
                quiet_start_minute = EXCLUDED.quiet_start_minute,
                quiet_end_minute = EXCLUDED.quiet_end_minute,
                timezone_offset_minutes = EXCLUDED.timezone_offset_minutes,
                updated_at = CURRENT_TIMESTAMP",
        )
        .bind(user_id as i32)
        .bind(settings.push_enabled)
        .bind(settings.dnd_until)
        .bind(settings.notify_private)
        .bind(settings.notify_group)
        .bind(settings.quiet_start_minute.map(|v| v as i32))
        .bind(settings.quiet_end_minute.map(|v| v as i32))
        .bind(settings.timezone_offset_minutes)
        .execute(&self.pool)
        .await?;
        Ok(settings.clone())
    }

    async fn set_conversation_mute(
        &self,
        user_id: u32,
        peer_id: u32,
        is_group: bool,
        muted: bool,
        muted_until: Option<i64>,
    ) -> Result<ConversationMuteInfo, DBError> {
        if muted {
            sqlx::query(
                "INSERT INTO conversation_mutes
                    (user_id, peer_id, is_group, is_muted, muted_until, updated_at)
                 VALUES ($1, $2, $3, TRUE, $4, CURRENT_TIMESTAMP)
                 ON CONFLICT (user_id, peer_id, is_group) DO UPDATE SET
                    is_muted = TRUE,
                    muted_until = EXCLUDED.muted_until,
                    updated_at = CURRENT_TIMESTAMP",
            )
            .bind(user_id as i32)
            .bind(peer_id as i32)
            .bind(is_group)
            .bind(muted_until)
            .execute(&self.pool)
            .await?;
            Ok(ConversationMuteInfo {
                peer_id,
                is_group,
                muted: true,
                muted_until,
            })
        } else {
            sqlx::query(
                "DELETE FROM conversation_mutes
                 WHERE user_id = $1 AND peer_id = $2 AND is_group = $3",
            )
            .bind(user_id as i32)
            .bind(peer_id as i32)
            .bind(is_group)
            .execute(&self.pool)
            .await?;
            Ok(ConversationMuteInfo {
                peer_id,
                is_group,
                muted: false,
                muted_until: None,
            })
        }
    }

    async fn get_conversation_mute(
        &self,
        user_id: u32,
        peer_id: u32,
        is_group: bool,
    ) -> Result<ConversationMuteInfo, DBError> {
        let row: Option<(bool, Option<i64>)> = sqlx::query_as(
            "SELECT is_muted, muted_until FROM conversation_mutes
             WHERE user_id = $1 AND peer_id = $2 AND is_group = $3",
        )
        .bind(user_id as i32)
        .bind(peer_id as i32)
        .bind(is_group)
        .fetch_optional(&self.pool)
        .await?;
        let now = chrono::Utc::now().timestamp_millis();
        match row {
            Some((is_muted, muted_until))
                if is_muted && muted_until.is_none_or(|until| until > now) =>
            {
                Ok(ConversationMuteInfo {
                    peer_id,
                    is_group,
                    muted: true,
                    muted_until,
                })
            }
            _ => Ok(ConversationMuteInfo {
                peer_id,
                is_group,
                muted: false,
                muted_until: None,
            }),
        }
    }

    async fn is_push_suppressed(
        &self,
        user_id: u32,
        peer_id: u32,
        is_group: bool,
        is_mention: bool,
        now: i64,
    ) -> Result<bool, DBError> {
        let settings = self.get_notification_settings(user_id).await?;
        if !settings.push_enabled || settings.dnd_until.is_some_and(|until| until > now) {
            return Ok(true);
        }
        if is_group && !settings.notify_group {
            return Ok(true);
        }
        if !is_group && !settings.notify_private {
            return Ok(true);
        }
        if let (Some(start), Some(end)) = (settings.quiet_start_minute, settings.quiet_end_minute) {
            let start = start.min(1439);
            let end = end.min(1439);
            if start != end {
                let local_ms = now + i64::from(settings.timezone_offset_minutes) * 60_000;
                let minute = (local_ms.div_euclid(60_000)).rem_euclid(1440) as u32;
                let in_quiet = if start < end {
                    minute >= start && minute < end
                } else {
                    minute >= start || minute < end
                };
                if in_quiet {
                    return Ok(true);
                }
            }
        }
        if is_mention {
            return Ok(false);
        }
        let mute = self
            .get_conversation_mute(user_id, peer_id, is_group)
            .await?;
        Ok(mute.muted)
    }

    async fn list_dead_letter_pushes(
        &self,
        limit: u32,
        offset: u32,
    ) -> Result<Vec<uchat_model::PushDeadLetterInfo>, DBError> {
        let rows: Vec<(i64, i64, i32, String, i32, Option<String>, i64)> = sqlx::query_as(
            "SELECT id, original_id, user_id, payload, attempts, last_error, failed_at
             FROM push_dead_letters
             ORDER BY failed_at DESC, id DESC
             LIMIT $1 OFFSET $2",
        )
        .bind(limit.clamp(1, 200) as i64)
        .bind(offset as i64)
        .fetch_all(&self.pool)
        .await?;
        Ok(rows
            .into_iter()
            .map(
                |(id, original_id, user_id, payload, attempts, last_error, failed_at)| {
                    uchat_model::PushDeadLetterInfo {
                        id: id.max(0) as u64,
                        original_id: original_id.max(0) as u64,
                        user_id: user_id.max(0) as u32,
                        payload,
                        attempts: attempts.max(0) as u32,
                        last_error,
                        failed_at,
                    }
                },
            )
            .collect())
    }

    async fn retry_dead_letter_push(&self, id: u64, now: i64) -> Result<bool, DBError> {
        let mut tx = self.pool.begin().await?;
        let row: Option<(i64, i32, String)> = sqlx::query_as(
            "SELECT original_id, user_id, payload FROM push_dead_letters WHERE id = $1 FOR UPDATE",
        )
        .bind(id as i64)
        .fetch_optional(&mut *tx)
        .await?;
        let Some((original_id, user_id, payload)) = row else {
            return Ok(false);
        };
        sqlx::query(
            "INSERT INTO push_outbox (id, user_id, payload, attempts, next_attempt_at, last_error)
             VALUES ($1, $2, $3, 0, $4, NULL)
             ON CONFLICT (id) DO UPDATE SET
                user_id = EXCLUDED.user_id, payload = EXCLUDED.payload,
                attempts = 0, next_attempt_at = EXCLUDED.next_attempt_at,
                last_error = NULL, locked_by = NULL, locked_until = NULL",
        )
        .bind(original_id)
        .bind(user_id)
        .bind(&payload)
        .bind(now)
        .execute(&mut *tx)
        .await?;
        sqlx::query("DELETE FROM push_dead_letters WHERE id = $1")
            .bind(id as i64)
            .execute(&mut *tx)
            .await?;
        tx.commit().await?;
        Ok(true)
    }

    async fn delete_dead_letter_push(&self, id: u64) -> Result<bool, DBError> {
        let result = sqlx::query("DELETE FROM push_dead_letters WHERE id = $1")
            .bind(id as i64)
            .execute(&self.pool)
            .await?;
        Ok(result.rows_affected() > 0)
    }
}
