//! PostgreSQL 消息互动实现：表情回应、收藏、置顶、会话内搜索。
use super::super::PgSqlDB;
use super::PgMessageRow;
use crate::db::error::DBError;
use std::collections::{BTreeMap, HashMap};
use uchat_model::{
    FavoriteMessage, GlobalSearchHit, MessageReactionUpdate, MessageType, ReactionGroup,
    SessionMessage,
};

fn escape_like(input: &str) -> String {
    input
        .replace('\\', "\\\\")
        .replace('%', "\\%")
        .replace('_', "\\_")
}

impl PgSqlDB {
    pub(super) async fn pg_get_message_by_id(
        &self,
        message_id: u64,
        is_group: bool,
    ) -> Result<Option<SessionMessage>, DBError> {
        let sql = if is_group {
            "SELECT id, sender_id, timestamp, message_type, message, reply_to_message_id, mentions
             FROM ugroup_messages WHERE id = $1"
        } else {
            "SELECT id, sender_id, timestamp, message_type, message, reply_to_message_id, mentions
             FROM messages WHERE id = $1"
        };
        let row: Option<PgMessageRow> = sqlx::query_as(sql)
            .bind(message_id as i64)
            .fetch_optional(&self.pool)
            .await?;
        Ok(row.map(PgMessageRow::into_session))
    }

    async fn pg_reaction_groups(
        &self,
        message_id: u64,
        is_group: bool,
    ) -> Result<Vec<ReactionGroup>, DBError> {
        let rows: Vec<(String, Vec<i32>)> = sqlx::query_as(
            "SELECT emoji, array_agg(user_id ORDER BY user_id)
             FROM message_reactions
             WHERE message_id = $1 AND is_group = $2
             GROUP BY emoji
             ORDER BY MIN(created_at), emoji",
        )
        .bind(message_id as i64)
        .bind(is_group)
        .fetch_all(&self.pool)
        .await?;
        Ok(rows
            .into_iter()
            .map(|(emoji, users)| ReactionGroup {
                emoji,
                user_ids: users
                    .into_iter()
                    .filter_map(|u| u32::try_from(u).ok())
                    .collect(),
            })
            .collect())
    }

    pub(super) async fn pg_set_message_reaction(
        &self,
        user_id: u32,
        message_id: u64,
        is_group: bool,
        emoji: &str,
        enabled: bool,
    ) -> Result<Vec<ReactionGroup>, DBError> {
        if enabled {
            sqlx::query(
                "INSERT INTO message_reactions (message_id, is_group, user_id, emoji)
                 VALUES ($1, $2, $3, $4)
                 ON CONFLICT (message_id, is_group, user_id, emoji) DO NOTHING",
            )
            .bind(message_id as i64)
            .bind(is_group)
            .bind(user_id as i32)
            .bind(emoji)
            .execute(&self.pool)
            .await?;
        } else {
            sqlx::query(
                "DELETE FROM message_reactions
                 WHERE message_id = $1 AND is_group = $2 AND user_id = $3 AND emoji = $4",
            )
            .bind(message_id as i64)
            .bind(is_group)
            .bind(user_id as i32)
            .bind(emoji)
            .execute(&self.pool)
            .await?;
        }
        self.pg_reaction_groups(message_id, is_group).await
    }

    pub(super) async fn pg_get_message_reactions(
        &self,
        message_id: u64,
        is_group: bool,
    ) -> Result<Vec<ReactionGroup>, DBError> {
        self.pg_reaction_groups(message_id, is_group).await
    }

    pub(super) async fn pg_list_conversation_reactions(
        &self,
        user_id: u32,
        peer_id: u32,
        is_group: bool,
    ) -> Result<Vec<MessageReactionUpdate>, DBError> {
        let rows: Vec<(i64, String, i32)> = if is_group {
            sqlx::query_as(
                "SELECT r.message_id, r.emoji, r.user_id
                 FROM message_reactions r
                 JOIN ugroup_messages m ON m.id = r.message_id
                 WHERE r.is_group = TRUE AND m.group_id = $1
                 ORDER BY r.message_id, r.created_at, r.emoji",
            )
            .bind(peer_id as i32)
            .fetch_all(&self.pool)
            .await?
        } else {
            sqlx::query_as(
                "SELECT r.message_id, r.emoji, r.user_id
                 FROM message_reactions r
                 JOIN messages m ON m.id = r.message_id
                 WHERE r.is_group = FALSE
                   AND ((m.sender_id = $1 AND m.receiver_id = $2)
                     OR (m.sender_id = $2 AND m.receiver_id = $1))
                 ORDER BY r.message_id, r.created_at, r.emoji",
            )
            .bind(user_id as i32)
            .bind(peer_id as i32)
            .fetch_all(&self.pool)
            .await?
        };
        let mut by_message: HashMap<u64, BTreeMap<String, Vec<u32>>> = HashMap::new();
        for (message_id, emoji, user_id) in rows {
            by_message
                .entry(message_id as u64)
                .or_default()
                .entry(emoji)
                .or_default()
                .push(user_id as u32);
        }
        let mut result: Vec<MessageReactionUpdate> = by_message
            .into_iter()
            .map(|(message_id, emojis)| MessageReactionUpdate {
                message_id,
                is_group,
                reactions: emojis
                    .into_iter()
                    .map(|(emoji, user_ids)| ReactionGroup { emoji, user_ids })
                    .collect(),
            })
            .collect();
        result.sort_by_key(|r| r.message_id);
        Ok(result)
    }

    pub(super) async fn pg_set_message_favorite(
        &self,
        user_id: u32,
        message_id: u64,
        is_group: bool,
        peer_id: u32,
        favorite: bool,
        now: i64,
    ) -> Result<(), DBError> {
        if favorite {
            sqlx::query(
                "INSERT INTO message_favorites (user_id, message_id, is_group, peer_id, created_at)
                 VALUES ($1, $2, $3, $4, $5)
                 ON CONFLICT (user_id, is_group, message_id) DO NOTHING",
            )
            .bind(user_id as i32)
            .bind(message_id as i64)
            .bind(is_group)
            .bind(peer_id as i32)
            .bind(now)
            .execute(&self.pool)
            .await?;
        } else {
            sqlx::query(
                "DELETE FROM message_favorites
                 WHERE user_id = $1 AND is_group = $2 AND message_id = $3",
            )
            .bind(user_id as i32)
            .bind(is_group)
            .bind(message_id as i64)
            .execute(&self.pool)
            .await?;
        }
        Ok(())
    }

    pub(super) async fn pg_list_message_favorites(
        &self,
        user_id: u32,
        before_ts: Option<i64>,
        before_id: Option<u64>,
        limit: u32,
    ) -> Result<Vec<FavoriteMessage>, DBError> {
        let cursor_id = before_id.and_then(|v| i64::try_from(v).ok());
        let rows: Vec<(i32, bool, i64, i64)> = sqlx::query_as(
            "SELECT peer_id, is_group, created_at, message_id
             FROM message_favorites
             WHERE user_id = $1
               AND ($2::bigint IS NULL OR created_at < $2
                    OR (created_at = $2 AND message_id < COALESCE($3::bigint, 9223372036854775807)))
             ORDER BY created_at DESC, message_id DESC
             LIMIT $4",
        )
        .bind(user_id as i32)
        .bind(before_ts)
        .bind(cursor_id)
        .bind(limit.clamp(1, 100) as i64)
        .fetch_all(&self.pool)
        .await?;
        let mut result = Vec::new();
        for (peer_id, is_group, created_at, message_id) in rows {
            if let Some(message) = self
                .pg_get_message_by_id(message_id as u64, is_group)
                .await?
            {
                result.push(FavoriteMessage {
                    message,
                    peer_id: peer_id as u32,
                    is_group,
                    favorited_at: created_at,
                });
            }
        }
        Ok(result)
    }

    pub(super) async fn pg_set_message_pin(
        &self,
        user_id: u32,
        message_id: u64,
        is_group: bool,
        peer_id: u32,
        pinned: bool,
        now: i64,
    ) -> Result<(), DBError> {
        if pinned {
            sqlx::query(
                "INSERT INTO pinned_messages (user_id, message_id, is_group, peer_id, pinned_at)
                 VALUES ($1, $2, $3, $4, $5)
                 ON CONFLICT (user_id, is_group, message_id)
                 DO UPDATE SET pinned_at = EXCLUDED.pinned_at, peer_id = EXCLUDED.peer_id",
            )
            .bind(user_id as i32)
            .bind(message_id as i64)
            .bind(is_group)
            .bind(peer_id as i32)
            .bind(now)
            .execute(&self.pool)
            .await?;
        } else {
            sqlx::query(
                "DELETE FROM pinned_messages
                 WHERE user_id = $1 AND is_group = $2 AND message_id = $3",
            )
            .bind(user_id as i32)
            .bind(is_group)
            .bind(message_id as i64)
            .execute(&self.pool)
            .await?;
        }
        Ok(())
    }

    pub(super) async fn pg_list_pinned_messages(
        &self,
        user_id: u32,
        peer_id: u32,
        is_group: bool,
    ) -> Result<Vec<SessionMessage>, DBError> {
        let rows: Vec<(i64,)> = sqlx::query_as(
            "SELECT message_id FROM pinned_messages
             WHERE user_id = $1 AND peer_id = $2 AND is_group = $3
             ORDER BY pinned_at DESC, message_id DESC LIMIT 50",
        )
        .bind(user_id as i32)
        .bind(peer_id as i32)
        .bind(is_group)
        .fetch_all(&self.pool)
        .await?;
        let mut result = Vec::new();
        for (message_id,) in rows {
            if let Some(message) = self
                .pg_get_message_by_id(message_id as u64, is_group)
                .await?
            {
                result.push(message);
            }
        }
        Ok(result)
    }

    pub(super) async fn pg_search_conversation_messages(
        &self,
        user_id: u32,
        peer_id: u32,
        is_group: bool,
        query: &str,
        before_ts: Option<i64>,
        before_id: Option<u64>,
        limit: u32,
    ) -> Result<Vec<SessionMessage>, DBError> {
        let pattern = format!("%{}%", escape_like(query));
        let cursor_id = before_id.and_then(|v| i64::try_from(v).ok());
        let rows: Vec<PgMessageRow> = if is_group {
            sqlx::query_as(
                r#"SELECT id, sender_id, timestamp, message_type, message, reply_to_message_id, mentions
                   FROM ugroup_messages
                   WHERE group_id = $1
                     AND message ILIKE $2 ESCAPE '\'
                     AND ($3::bigint IS NULL OR timestamp < $3
                          OR (timestamp = $3 AND id < COALESCE($4::bigint, 9223372036854775807)))
                   ORDER BY timestamp DESC, id DESC
                   LIMIT $5"#,
            )
            .bind(peer_id as i32)
            .bind(&pattern)
            .bind(before_ts)
            .bind(cursor_id)
            .bind(limit.clamp(1, 100) as i64)
            .fetch_all(&self.pool)
            .await?
        } else {
            sqlx::query_as(
                r#"SELECT id, sender_id, timestamp, message_type, message, reply_to_message_id, mentions
                   FROM messages
                   WHERE ((sender_id = $1 AND receiver_id = $2)
                       OR (sender_id = $2 AND receiver_id = $1))
                     AND message ILIKE $3 ESCAPE '\'
                     AND ($4::bigint IS NULL OR timestamp < $4
                          OR (timestamp = $4 AND id < COALESCE($5::bigint, 9223372036854775807)))
                   ORDER BY timestamp DESC, id DESC
                   LIMIT $6"#,
            )
            .bind(user_id as i32)
            .bind(peer_id as i32)
            .bind(&pattern)
            .bind(before_ts)
            .bind(cursor_id)
            .bind(limit.clamp(1, 100) as i64)
            .fetch_all(&self.pool)
            .await?
        };
        Ok(rows.into_iter().map(PgMessageRow::into_session).collect())
    }

    pub(super) async fn pg_search_global_messages(
        &self,
        user_id: u32,
        query: &str,
        before_ts: Option<i64>,
        before_id: Option<u64>,
        before_group: Option<bool>,
        limit: u32,
    ) -> Result<Vec<GlobalSearchHit>, DBError> {
        use sqlx::Row;
        let pattern = format!("%{}%", escape_like(query));
        let cursor_id = before_id.unwrap_or(0) as i64;
        let cursor_group = before_group.unwrap_or(false);
        let rows = sqlx::query(
            r#"WITH hits AS (
                SELECT CASE WHEN m.sender_id = $1 THEN m.receiver_id ELSE m.sender_id END AS peer_id,
                       FALSE AS is_group, m.id, m.sender_id, m.timestamp, m.message_type::text,
                       m.message, m.reply_to_message_id, m.mentions
                FROM messages m
                WHERE (m.sender_id = $1 OR m.receiver_id = $1)
                  AND m.message ILIKE $2 ESCAPE '\'
                  AND ($3::bigint IS NULL OR (m.timestamp, m.id, FALSE) < ($3, $4, $5))
                UNION ALL
                SELECT gm.group_id AS peer_id, TRUE AS is_group, gm.id, gm.sender_id, gm.timestamp,
                       gm.message_type::text, gm.message, gm.reply_to_message_id, gm.mentions
                FROM ugroup_messages gm
                JOIN group_members memb ON memb.group_id = gm.group_id AND memb.user_id = $1
                WHERE gm.message ILIKE $2 ESCAPE '\'
                  AND ($3::bigint IS NULL OR (gm.timestamp, gm.id, TRUE) < ($3, $4, $5))
            )
            SELECT peer_id, is_group, id, sender_id, timestamp, message_type, message,
                   reply_to_message_id, mentions
            FROM hits
            ORDER BY timestamp DESC, id DESC, is_group DESC
            LIMIT $6"#,
        )
        .bind(user_id as i32)
        .bind(&pattern)
        .bind(before_ts)
        .bind(cursor_id)
        .bind(cursor_group)
        .bind(limit.clamp(1, 100) as i64)
        .fetch_all(&self.pool)
        .await?;
        Ok(rows
            .into_iter()
            .map(|r| {
                let type_str: String = r.get(5);
                let mentions: Vec<i32> = r.get(8);
                GlobalSearchHit {
                    peer_id: r.get::<i32, _>(0) as u32,
                    is_group: r.get::<bool, _>(1),
                    message: SessionMessage {
                        message_id: r.get::<i64, _>(2) as u64,
                        sender_id: r.get::<i32, _>(3) as u32,
                        timestamp: r.get::<i64, _>(4),
                        message_type: type_str.parse().unwrap_or(MessageType::Text),
                        message: r.get::<String, _>(6),
                        reply_to_message_id: r
                            .get::<Option<i64>, _>(7)
                            .and_then(|v| u64::try_from(v).ok()),
                        mentions: super::mentions_to_u32(mentions),
                    },
                }
            })
            .collect())
    }

    pub(super) async fn pg_export_conversation_messages(
        &self,
        user_id: u32,
        peer_id: u32,
        is_group: bool,
        before_ts: Option<i64>,
        before_id: Option<u64>,
        limit: u32,
    ) -> Result<Vec<SessionMessage>, DBError> {
        let cursor_id = before_id.and_then(|v| i64::try_from(v).ok());
        let rows: Vec<PgMessageRow> = if is_group {
            sqlx::query_as(
                "SELECT id, sender_id, timestamp, message_type, message, reply_to_message_id, mentions
                 FROM ugroup_messages
                 WHERE group_id = $1
                   AND ($2::bigint IS NULL OR timestamp < $2
                        OR (timestamp = $2 AND id < COALESCE($3::bigint, 9223372036854775807)))
                 ORDER BY timestamp DESC, id DESC
                 LIMIT $4",
            )
            .bind(peer_id as i32)
            .bind(before_ts)
            .bind(cursor_id)
            .bind(limit.clamp(1, 500) as i64)
            .fetch_all(&self.pool)
            .await?
        } else {
            sqlx::query_as(
                "SELECT id, sender_id, timestamp, message_type, message, reply_to_message_id, mentions
                 FROM messages
                 WHERE ((sender_id = $1 AND receiver_id = $2)
                     OR (sender_id = $2 AND receiver_id = $1))
                   AND ($3::bigint IS NULL OR timestamp < $3
                        OR (timestamp = $3 AND id < COALESCE($4::bigint, 9223372036854775807)))
                 ORDER BY timestamp DESC, id DESC
                 LIMIT $5",
            )
            .bind(user_id as i32)
            .bind(peer_id as i32)
            .bind(before_ts)
            .bind(cursor_id)
            .bind(limit.clamp(1, 500) as i64)
            .fetch_all(&self.pool)
            .await?
        };
        Ok(rows.into_iter().map(PgMessageRow::into_session).collect())
    }

    pub(super) async fn pg_archive_messages_before(
        &self,
        cutoff_ms: i64,
        batch_size: u32,
    ) -> Result<(u64, u64), DBError> {
        let batch = batch_size.clamp(1, 10_000) as i64;
        let private_count: i64 = sqlx::query_scalar(
            "WITH moved AS (
                SELECT id, sender_id, receiver_id, message_type, message, timestamp, updated_at,
                       edited_at, recalled, reply_to_message_id, mentions
                FROM messages
                WHERE timestamp < $1
                ORDER BY timestamp ASC, id ASC
                LIMIT $2
                FOR UPDATE SKIP LOCKED
             ), ins AS (
                INSERT INTO messages_archive
                    (id, sender_id, receiver_id, message_type, message, timestamp, updated_at,
                     edited_at, recalled, reply_to_message_id, mentions)
                SELECT id, sender_id, receiver_id, message_type, message, timestamp, updated_at,
                       edited_at, recalled, reply_to_message_id, mentions
                FROM moved
                ON CONFLICT (id) DO NOTHING
                RETURNING id
             ), del AS (
                DELETE FROM messages WHERE id IN (SELECT id FROM ins) RETURNING id
             ), dr AS (
                DELETE FROM message_reactions
                WHERE is_group = FALSE AND message_id IN (SELECT id FROM del)
             ), df AS (
                DELETE FROM message_favorites
                WHERE is_group = FALSE AND message_id IN (SELECT id FROM del)
             ), dp AS (
                DELETE FROM pinned_messages
                WHERE is_group = FALSE AND message_id IN (SELECT id FROM del)
             )
             SELECT COUNT(*) FROM del",
        )
        .bind(cutoff_ms)
        .bind(batch)
        .fetch_one(&self.pool)
        .await?;
        let group_count: i64 = sqlx::query_scalar(
            "WITH moved AS (
                SELECT id, group_id, sender_id, message_type, message, timestamp, updated_at,
                       edited_at, recalled, reply_to_message_id, mentions
                FROM ugroup_messages
                WHERE timestamp < $1
                ORDER BY timestamp ASC, id ASC
                LIMIT $2
                FOR UPDATE SKIP LOCKED
             ), ins AS (
                INSERT INTO ugroup_messages_archive
                    (id, group_id, sender_id, message_type, message, timestamp, updated_at,
                     edited_at, recalled, reply_to_message_id, mentions)
                SELECT id, group_id, sender_id, message_type, message, timestamp, updated_at,
                       edited_at, recalled, reply_to_message_id, mentions
                FROM moved
                ON CONFLICT (id) DO NOTHING
                RETURNING id
             ), del AS (
                DELETE FROM ugroup_messages WHERE id IN (SELECT id FROM ins) RETURNING id
             ), dr AS (
                DELETE FROM message_reactions
                WHERE is_group = TRUE AND message_id IN (SELECT id FROM del)
             ), df AS (
                DELETE FROM message_favorites
                WHERE is_group = TRUE AND message_id IN (SELECT id FROM del)
             ), dp AS (
                DELETE FROM pinned_messages
                WHERE is_group = TRUE AND message_id IN (SELECT id FROM del)
             )
             SELECT COUNT(*) FROM del",
        )
        .bind(cutoff_ms)
        .bind(batch)
        .fetch_one(&self.pool)
        .await?;
        Ok((private_count.max(0) as u64, group_count.max(0) as u64))
    }
}
