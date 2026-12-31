use super::super::PgSqlDB;
use super::mentions_to_u32;
use crate::db::error::DBError;
use sqlx::Row;
use uchat_model::{MessageChange, MessageType, SessionMessage};

impl PgSqlDB {
    pub(super) async fn pg_get_message_changes(
        &self,
        user_id: u32,
        since: i64,
        after_id: u64,
        after_group: bool,
        limit: u32,
    ) -> Result<Vec<MessageChange>, DBError> {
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
                    m.timestamp,
                    m.reply_to_message_id,
                    m.mentions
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
                    gm.timestamp,
                    gm.reply_to_message_id,
                    gm.mentions
                FROM ugroup_messages gm
                JOIN group_members memb ON memb.group_id = gm.group_id AND memb.user_id = $1
             )
             SELECT peer_id, is_group, updated_at, id, sender_id, message_type,
                    message, timestamp, reply_to_message_id, mentions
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
                        reply_to_message_id: r
                            .get::<Option<i64>, _>(8)
                            .and_then(|v| u64::try_from(v).ok()),
                        mentions: mentions_to_u32(r.get::<Vec<i32>, _>(9)),
                    },
                }
            })
            .collect())
    }
}
