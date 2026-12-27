use super::MysqlDB;
use crate::db::{MessageDB, error::DBError};
use anyhow::Result;
use async_trait::async_trait;
use chrono::Utc;
use sqlx::Row;
use std::collections::HashMap;
use uchat_model::{IdMessagePair, MessageMeta, MessageType, SessionMessage};

#[derive(sqlx::FromRow)]
struct MySqlMessageRow {
    id: u64,
    sender_id: u32,
    timestamp: i64,
    message_type: MessageType,
    message: String,
}

impl MySqlMessageRow {
    fn into_session(self) -> SessionMessage {
        SessionMessage {
            message_id: self.id,
            sender_id: self.sender_id,
            timestamp: self.timestamp,
            message_type: self.message_type,
            message: self.message,
        }
    }
}

#[derive(sqlx::FromRow)]
struct MySqlPeerMessageRow {
    peer_id: u32,
    id: u64,
    sender_id: u32,
    timestamp: i64,
    message_type: MessageType,
    message: String,
}

impl MySqlPeerMessageRow {
    fn into_pair(self) -> IdMessagePair {
        IdMessagePair {
            id: self.peer_id,
            message: SessionMessage {
                message_id: self.id,
                sender_id: self.sender_id,
                timestamp: self.timestamp,
                message_type: self.message_type,
                message: self.message,
            },
        }
    }
}

#[async_trait]
impl MessageDB for MysqlDB {
    /// 添加私聊信息聊天记录，返回消息的时间戳
    /// 注意：这里的时间戳是秒级别的，返回值是 u64 类型
    /// 发送者和接收者的 ID 都是 u32 类型
    /// 消息类型是 MessageType 枚举，消息内容是字符串
    /// 该函数会将消息插入到 messages 表中，并返回当前的时间和message_id
    async fn add_message(
        &self,
        sender: u32,
        receiver: u32,
        message_type: MessageType,
        message: &str,
    ) -> Result<(i64, u64), DBError> {
        let now_ts = Utc::now().timestamp_millis(); // 毫秒级时间戳

        let result = sqlx::query(
            r#"
        INSERT INTO messages (sender_id, receiver_id, message_type, message, timestamp)
        VALUES (?, ?, ?, ?, ?)
        "#,
        )
        .bind(sender)
        .bind(receiver)
        .bind(message_type.to_string())
        .bind(message)
        .bind(now_ts)
        .execute(&self.pool)
        .await?;

        Ok((now_ts, result.last_insert_id()))
    }

    /// 添加群聊消息记录，返回消息的时间戳
    /// 注意：这里的时间戳是秒级别的，返回值是 u64 类型
    /// 群聊 ID 是 u32 类型，发送者 ID 是 u32 类型，消息内容是字符串
    async fn add_group_message(
        &self,
        group_id: u32,
        sender: u32,
        message_type: MessageType,
        message: &str,
    ) -> Result<(i64, u64), DBError> {
        let timestamp = Utc::now().timestamp_millis(); // 毫秒级时间戳

        let result = sqlx::query(
            r#"
        INSERT INTO ugroup_messages (group_id, sender_id, message_type, message, timestamp)
        VALUES (?, ?, ?, ?, ?)
        "#,
        )
        .bind(group_id)
        .bind(sender)
        .bind(message_type.to_string())
        .bind(message)
        .bind(timestamp)
        .execute(&self.pool)
        .await?;

        Ok((timestamp, result.last_insert_id()))
    }

    /// 获取私聊聊天记录
    /// 返回值为元组，元组的第一个元素是发送者的id，第二个元素是timestap，第三个元素是消息内容
    /// offset是消息分组，一组消息30条，0代表最近的30条，1代表30-60条，以此类推
    async fn get_messages(
        &self,
        sender: u32,
        receiver: u32,
        offset: u32,
    ) -> Result<Vec<SessionMessage>, DBError> {
        // 每页显示的消息数
        let limit = 30;
        // 计算要偏移的数量
        let offset_rows = offset * limit;

        let rows = sqlx::query_as::<_, MySqlMessageRow>(
            r#"
            SELECT id, sender_id, `timestamp`, message_type, message
            FROM messages
            WHERE (sender_id = ? AND receiver_id = ?)
               OR (sender_id = ? AND receiver_id = ?)
            ORDER BY `timestamp` ASC
            LIMIT ? OFFSET ?
            "#,
        )
        .bind(sender)
        .bind(receiver)
        .bind(receiver)
        .bind(sender)
        .bind(limit)
        .bind(offset_rows)
        .fetch_all(&self.pool)
        .await?;
        Ok(rows
            .into_iter()
            .map(MySqlMessageRow::into_session)
            .collect())
    }

    /// 获取群聊聊天记录
    /// 返回值为元组，元组的第一个元素是发送者的id，第二个元素是timestap，第三个元素是消息内容
    /// offset是消息分组，一组消息30条，0代表最近的30条，1代表30-60条，以此类推
    async fn get_group_messages(
        &self,
        group_id: u32,
        offset: u32,
    ) -> Result<Vec<SessionMessage>, DBError> {
        let limit = 30;
        let offset_rows = offset * limit;

        let rows = sqlx::query_as::<_, MySqlMessageRow>(
            r#"
            SELECT id, sender_id, `timestamp`, message_type, message
            FROM ugroup_messages
            WHERE group_id = ?
            ORDER BY `timestamp` ASC
            LIMIT ? OFFSET ?
            "#,
        )
        .bind(group_id)
        .bind(limit)
        .bind(offset_rows)
        .fetch_all(&self.pool)
        .await?;
        Ok(rows
            .into_iter()
            .map(MySqlMessageRow::into_session)
            .collect())
    }
    /// 获取某群聊最新一条消息时间戳
    async fn get_latest_timestamp_of_group(&self, group_id: u32) -> Result<Option<i64>, DBError> {
        let ts: Option<i64> = sqlx::query_scalar(
            "SELECT `timestamp` FROM ugroup_messages WHERE group_id = ? ORDER BY `timestamp` DESC LIMIT 1",
        )
        .bind(group_id)
        .fetch_optional(&self.pool)
        .await?;
        Ok(ts)
    }

    /// 用户加入群聊的所有的群消息最后的时间戳
    async fn get_latest_timestamps_of_all_groups(
        &self,
        user_id: u32,
    ) -> Result<HashMap<u32, i64>, DBError> {
        let rows = sqlx::query(
            "SELECT m.group_id, MAX(m.`timestamp`) FROM ugroup_messages m
             JOIN group_members um ON um.group_id = m.group_id
             WHERE um.user_id = ? GROUP BY m.group_id",
        )
        .bind(user_id)
        .fetch_all(&self.pool)
        .await?;
        let mut result = HashMap::new();
        for row in rows {
            let group_id: u32 = row.get(0);
            let ts: Option<i64> = row.get(1);
            if let Some(ts) = ts {
                result.insert(group_id, ts);
            }
        }
        Ok(result)
    }
    /// 当前用户所有群聊中最新的一条消息的时间戳（全局最大）
    async fn get_latest_timestamp_of_all_group_messages(
        &self,
        user_id: u32,
    ) -> Result<Option<i64>, DBError> {
        let ts: Option<i64> = sqlx::query_scalar(
            "SELECT MAX(m.`timestamp`) FROM ugroup_messages m
             JOIN group_members gm ON m.group_id = gm.group_id
             WHERE gm.user_id = ?",
        )
        .bind(user_id)
        .fetch_one(&self.pool)
        .await?;
        Ok(ts)
    }
    /// 某个群某时间之后的消息
    async fn get_group_messages_after_timestamp(
        &self,
        group_id: u32,
        after: i64,
        after_id: Option<u64>,
        limit: u32,
    ) -> Result<Vec<SessionMessage>, DBError> {
        let rows = if let Some(after_id) = after_id {
            sqlx::query_as::<_, MySqlMessageRow>(
                r#"
                SELECT id, sender_id, `timestamp`, message_type, message
                FROM ugroup_messages
                WHERE group_id = ?
                  AND (`timestamp` > ? OR (`timestamp` = ? AND id > ?))
                ORDER BY `timestamp` ASC, id ASC
                LIMIT ?
                "#,
            )
            .bind(group_id)
            .bind(after)
            .bind(after)
            .bind(after_id)
            .bind(limit as i64)
            .fetch_all(&self.pool)
            .await?
        } else {
            sqlx::query_as::<_, MySqlMessageRow>(
                r#"
                SELECT id, sender_id, `timestamp`, message_type, message
                FROM ugroup_messages
                WHERE group_id = ?
                  AND `timestamp` > ?
                ORDER BY `timestamp` ASC, id ASC
                LIMIT ?
                "#,
            )
            .bind(group_id)
            .bind(after)
            .bind(limit as i64)
            .fetch_all(&self.pool)
            .await?
        };
        Ok(rows
            .into_iter()
            .map(MySqlMessageRow::into_session)
            .collect())
    }
    // 当前用户所有群某时间之后的消息
    async fn get_all_group_messages_after_timestamp(
        &self,
        user_id: u32,
        after: i64,
        after_id: Option<u64>,
        limit: u32,
    ) -> Result<Vec<IdMessagePair>, DBError> {
        let rows = if let Some(after_id) = after_id {
            sqlx::query_as::<_, MySqlPeerMessageRow>(
                r#"
                SELECT
                    m.group_id AS peer_id,
                    m.id,
                    m.sender_id,
                    m.`timestamp`,
                    m.message_type,
                    m.message
                FROM ugroup_messages m
                JOIN group_members um ON m.group_id = um.group_id
                WHERE um.user_id = ?
                  AND (m.`timestamp` > ? OR (m.`timestamp` = ? AND m.id > ?))
                ORDER BY m.`timestamp` ASC, m.id ASC
                LIMIT ?
                "#,
            )
            .bind(user_id)
            .bind(after)
            .bind(after)
            .bind(after_id)
            .bind(limit as i64)
            .fetch_all(&self.pool)
            .await?
        } else {
            sqlx::query_as::<_, MySqlPeerMessageRow>(
                r#"
                SELECT
                    m.group_id AS peer_id,
                    m.id,
                    m.sender_id,
                    m.`timestamp`,
                    m.message_type,
                    m.message
                FROM ugroup_messages m
                JOIN group_members um ON m.group_id = um.group_id
                WHERE um.user_id = ?
                  AND m.`timestamp` > ?
                ORDER BY m.`timestamp` ASC, m.id ASC
                LIMIT ?
                "#,
            )
            .bind(user_id)
            .bind(after)
            .bind(limit as i64)
            .fetch_all(&self.pool)
            .await?
        };

        Ok(rows
            .into_iter()
            .map(MySqlPeerMessageRow::into_pair)
            .collect())
    }
    /// 获取与某个用户的最后一条私聊消息时间戳
    async fn get_latest_timestamp_with_user(
        &self,
        user1_id: u32,
        user2_id: u32,
    ) -> Result<Option<i64>, DBError> {
        let ts: Option<i64> = sqlx::query_scalar(
            "SELECT MAX(`timestamp`) FROM messages
             WHERE (sender_id = ? AND receiver_id = ?)
                OR (sender_id = ? AND receiver_id = ?)",
        )
        .bind(user1_id)
        .bind(user2_id)
        .bind(user2_id)
        .bind(user1_id)
        .fetch_one(&self.pool)
        .await?;
        Ok(ts)
    }
    /// 获取当前用户所有私聊会话的最后时间戳（按对方用户 ID 映射）
    async fn get_latest_timestamps_of_all_private_chats(
        &self,
        user_id: u32,
    ) -> Result<HashMap<u32, i64>, DBError> {
        let rows = sqlx::query(
            "SELECT CASE WHEN sender_id = ? THEN receiver_id ELSE sender_id END AS peer_id,
                    MAX(`timestamp`)
             FROM messages WHERE sender_id = ? OR receiver_id = ?
             GROUP BY peer_id",
        )
        .bind(user_id)
        .bind(user_id)
        .bind(user_id)
        .fetch_all(&self.pool)
        .await?;
        let mut result = HashMap::new();
        for row in rows {
            let peer_id: u32 = row.get(0);
            let ts: Option<i64> = row.get(1);
            if let Some(ts) = ts {
                result.insert(peer_id, ts);
            }
        }
        Ok(result)
    }
    /// 获取当前用户所有私聊中最新的一条消息时间戳（全局最大）
    async fn get_latest_timestamp_of_all_private_messages(
        &self,
        user_id: u32,
    ) -> Result<Option<i64>, DBError> {
        let ts: Option<i64> = sqlx::query_scalar(
            "SELECT MAX(`timestamp`) FROM messages WHERE sender_id = ? OR receiver_id = ?",
        )
        .bind(user_id)
        .bind(user_id)
        .fetch_one(&self.pool)
        .await?;
        Ok(ts)
    }
    /// 获取与某个用户某时间之后的聊天记录（时间递增）
    async fn get_private_messages_after_timestamp(
        &self,
        user1_id: u32,
        user2_id: u32,
        after: i64,
        after_id: Option<u64>,
        limit: u32,
    ) -> Result<Vec<SessionMessage>, DBError> {
        let rows = if let Some(after_id) = after_id {
            sqlx::query_as::<_, MySqlMessageRow>(
                r#"
                SELECT id, sender_id, `timestamp`, message_type, message
                FROM messages
                WHERE ((sender_id = ? AND receiver_id = ?) OR (sender_id = ? AND receiver_id = ?))
                  AND (`timestamp` > ? OR (`timestamp` = ? AND id > ?))
                ORDER BY `timestamp` ASC, id ASC
                LIMIT ?
                "#,
            )
            .bind(user1_id)
            .bind(user2_id)
            .bind(user2_id)
            .bind(user1_id)
            .bind(after)
            .bind(after)
            .bind(after_id)
            .bind(limit as i64)
            .fetch_all(&self.pool)
            .await?
        } else {
            sqlx::query_as::<_, MySqlMessageRow>(
                r#"
                SELECT id, sender_id, `timestamp`, message_type, message
                FROM messages
                WHERE ((sender_id = ? AND receiver_id = ?) OR (sender_id = ? AND receiver_id = ?))
                  AND `timestamp` > ?
                ORDER BY `timestamp` ASC, id ASC
                LIMIT ?
                "#,
            )
            .bind(user1_id)
            .bind(user2_id)
            .bind(user2_id)
            .bind(user1_id)
            .bind(after)
            .bind(limit as i64)
            .fetch_all(&self.pool)
            .await?
        };
        Ok(rows
            .into_iter()
            .map(MySqlMessageRow::into_session)
            .collect())
    }
    /// 获取所有私聊消息中某时间之后的所有聊天记录（带对方 ID）
    async fn get_all_private_messages_after_timestamp(
        &self,
        user_id: u32,
        after: i64,
        after_id: Option<u64>,
        limit: u32,
    ) -> Result<Vec<IdMessagePair>, DBError> {
        let rows = if let Some(after_id) = after_id {
            sqlx::query_as::<_, MySqlPeerMessageRow>(
                r#"
                SELECT
                    CASE
                        WHEN sender_id = ? THEN receiver_id
                        ELSE sender_id
                    END AS peer_id,
                    id,
                    sender_id,
                    `timestamp`,
                    message_type,
                    message
                FROM messages
                WHERE (sender_id = ? OR receiver_id = ?)
                  AND (`timestamp` > ? OR (`timestamp` = ? AND id > ?))
                ORDER BY `timestamp` ASC, id ASC
                LIMIT ?
                "#,
            )
            .bind(user_id)
            .bind(user_id)
            .bind(user_id)
            .bind(after)
            .bind(after)
            .bind(after_id)
            .bind(limit as i64)
            .fetch_all(&self.pool)
            .await?
        } else {
            sqlx::query_as::<_, MySqlPeerMessageRow>(
                r#"
                SELECT
                    CASE
                        WHEN sender_id = ? THEN receiver_id
                        ELSE sender_id
                    END AS peer_id,
                    id,
                    sender_id,
                    `timestamp`,
                    message_type,
                    message
                FROM messages
                WHERE (sender_id = ? OR receiver_id = ?)
                  AND `timestamp` > ?
                ORDER BY `timestamp` ASC, id ASC
                LIMIT ?
                "#,
            )
            .bind(user_id)
            .bind(user_id)
            .bind(user_id)
            .bind(after)
            .bind(limit as i64)
            .fetch_all(&self.pool)
            .await?
        };

        Ok(rows
            .into_iter()
            .map(MySqlPeerMessageRow::into_pair)
            .collect())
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
             VALUES (?, ?, ?, ?, ?)
             ON DUPLICATE KEY UPDATE
                last_read_message_id = GREATEST(last_read_message_id, VALUES(last_read_message_id)),
                last_read_timestamp = GREATEST(last_read_timestamp, VALUES(last_read_timestamp)),
                updated_at = CURRENT_TIMESTAMP",
        )
        .bind(user_id)
        .bind(peer_id)
        .bind(is_group)
        .bind(message_id)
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
             WHERE user_id = ? AND peer_id = ? AND is_group = ?",
        )
        .bind(user_id)
        .bind(peer_id)
        .bind(is_group)
        .fetch_optional(&self.pool)
        .await?;
        Ok(row.map(|r| uchat_model::ConversationReadCursor {
            peer_id: r.get::<u32, _>(0),
            is_group: r.get::<bool, _>(1),
            last_read_message_id: r.get::<u64, _>(2),
            last_read_timestamp: r.get::<i64, _>(3),
        }))
    }

    async fn get_message_meta(
        &self,
        message_id: u64,
        is_group: bool,
    ) -> Result<Option<MessageMeta>, DBError> {
        if is_group {
            let row = sqlx::query(
                "SELECT id, sender_id, group_id, message_type, timestamp
                 FROM ugroup_messages WHERE id = ?",
            )
            .bind(message_id)
            .fetch_optional(&self.pool)
            .await?;
            Ok(row.map(|r| {
                let type_str: String = r.get(3);
                MessageMeta {
                    message_id: r.get::<u64, _>(0),
                    sender_id: r.get::<u32, _>(1),
                    peer_id: r.get::<u32, _>(2),
                    message_type: type_str.parse().unwrap_or(MessageType::Text),
                    timestamp: r.get::<i64, _>(4),
                }
            }))
        } else {
            let row = sqlx::query(
                "SELECT id, sender_id, receiver_id, message_type, timestamp
                 FROM messages WHERE id = ?",
            )
            .bind(message_id)
            .fetch_optional(&self.pool)
            .await?;
            Ok(row.map(|r| {
                let type_str: String = r.get(3);
                MessageMeta {
                    message_id: r.get::<u64, _>(0),
                    sender_id: r.get::<u32, _>(1),
                    peer_id: r.get::<u32, _>(2),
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
    ) -> Result<u64, DBError> {
        let result = if is_group {
            sqlx::query("UPDATE ugroup_messages SET message = ? WHERE id = ?")
                .bind(content)
                .bind(message_id)
                .execute(&self.pool)
                .await?
        } else {
            sqlx::query("UPDATE messages SET message = ? WHERE id = ?")
                .bind(content)
                .bind(message_id)
                .execute(&self.pool)
                .await?
        };
        Ok(result.rows_affected())
    }
}
