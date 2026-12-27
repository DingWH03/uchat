use super::MysqlDB;
use crate::db::{ManagerDB, error::DBError};
use anyhow::Result;
use async_trait::async_trait;
use sqlx::Row;
use uchat_model::{
    FullPrivateMessage, ManagerUserSimpleInfo, MessageType, PreviewPrivateMessage, RoleType,
};

#[async_trait]
impl ManagerDB for MysqlDB {
    /// 用户总数量
    async fn get_user_count(&self) -> Result<u32, DBError> {
        let count: i64 = sqlx::query_scalar("SELECT COUNT(id) FROM users")
            .fetch_one(&self.pool)
            .await?;
        Ok(count as u32)
    }
    /// 获取全部用户
    async fn get_all_user(&self) -> Result<Vec<ManagerUserSimpleInfo>, DBError> {
        let rows = sqlx::query("SELECT id, username, role FROM users")
            .fetch_all(&self.pool)
            .await?;
        let mut users = Vec::with_capacity(rows.len());
        for row in rows {
            let role_str: String = row.get(2);
            let role = role_str.parse::<RoleType>().map_err(|_| {
                crate::db::error::DBError::Other(format!("invalid role: {role_str}"))
            })?;
            users.push(ManagerUserSimpleInfo {
                user_id: row.get(0),
                username: row.get(1),
                role,
            });
        }
        Ok(users)
    }

    /// 改变身份
    async fn change_user_role(&self, userid: u32, role: RoleType) -> Result<(), DBError> {
        sqlx::query("UPDATE users SET role = ? WHERE id = ?")
            .bind(role.to_string())
            .bind(userid)
            .execute(&self.pool)
            .await?;
        Ok(())
    }
    /// 获取服务器前N条消息
    async fn get_recent_messages(
        &self,
        count: u32,
        offset: u32,
    ) -> Result<Vec<PreviewPrivateMessage>, DBError> {
        let rows = sqlx::query(
            r#"
            SELECT
                id, sender_id, sender_username, receiver_id, receiver_username,
                CAST(message_type AS CHAR), message_preview, timestamp
            FROM recent_private_messages_view
            ORDER BY timestamp DESC
            LIMIT ? OFFSET ?
            "#,
        )
        .bind(count)
        .bind(offset)
        .fetch_all(&self.pool)
        .await?;
        Ok(rows
            .into_iter()
            .map(|r| PreviewPrivateMessage {
                id: r.get::<u64, _>(0),
                sender_id: r.get::<u32, _>(1),
                sender_username: r.get::<String, _>(2),
                receiver_id: r.get::<u32, _>(3),
                receiver_username: r.get::<String, _>(4),
                message_type: r.get::<String, _>(5).parse().unwrap_or(MessageType::Text),
                message_preview: r.get::<String, _>(6),
                timestamp: r.get::<i64, _>(7),
            })
            .collect())
    }
    /// 获取某用户前N条消息(包括收发的)
    async fn get_user_recent_messages(
        &self,
        count: u32,
        offset: u32,
        user_id: u32,
    ) -> Result<Vec<PreviewPrivateMessage>, DBError> {
        let rows = sqlx::query(
            r#"
            SELECT
                id, sender_id, sender_username, receiver_id, receiver_username,
                CAST(message_type AS CHAR), message_preview, timestamp
            FROM recent_private_messages_view
            WHERE sender_id = ? OR receiver_id = ?
            ORDER BY timestamp DESC
            LIMIT ? OFFSET ?
            "#,
        )
        .bind(user_id)
        .bind(user_id)
        .bind(count)
        .bind(offset)
        .fetch_all(&self.pool)
        .await?;
        Ok(rows
            .into_iter()
            .map(|r| PreviewPrivateMessage {
                id: r.get::<u64, _>(0),
                sender_id: r.get::<u32, _>(1),
                sender_username: r.get::<String, _>(2),
                receiver_id: r.get::<u32, _>(3),
                receiver_username: r.get::<String, _>(4),
                message_type: r.get::<String, _>(5).parse().unwrap_or(MessageType::Text),
                message_preview: r.get::<String, _>(6),
                timestamp: r.get::<i64, _>(7),
            })
            .collect())
    }
    /// 根据message_id删除某条聊天记录
    async fn delete_private_message(&self, message_id: u64) -> Result<u64, DBError> {
        let result = sqlx::query("DELETE FROM messages WHERE id = ?")
            .bind(message_id)
            .execute(&self.pool)
            .await?;
        Ok(result.rows_affected())
    }
    /// 获取一条私聊消息
    async fn get_private_message(&self, message_id: u64) -> Result<FullPrivateMessage, DBError> {
        let row = sqlx::query(
            "SELECT m.id, m.sender_id, s.username, m.receiver_id, r.username,
                    m.message_type, m.message, m.timestamp
             FROM messages m
             JOIN users s ON m.sender_id = s.id
             JOIN users r ON m.receiver_id = r.id
             WHERE m.id = ?",
        )
        .bind(message_id)
        .fetch_optional(&self.pool)
        .await?;
        match row {
            Some(row) => {
                let type_str: String = row.get(5);
                let message_type = type_str
                    .parse::<MessageType>()
                    .map_err(|_| DBError::Other("Invalid message_type".into()))?;
                Ok(FullPrivateMessage {
                    id: row.get(0),
                    sender_id: row.get(1),
                    sender_username: row.get(2),
                    receiver_id: row.get(3),
                    receiver_username: row.get(4),
                    message_type,
                    message: row.get(6),
                    timestamp: row.get(7),
                })
            }
            None => Err(DBError::NotFound),
        }
    }

    async fn get_recent_group_messages(
        &self,
        count: u32,
        offset: u32,
    ) -> Result<Vec<uchat_model::PreviewGroupMessage>, DBError> {
        let rows = sqlx::query(
            "SELECT m.id, m.group_id, g.name, m.sender_id, s.username,
                    m.message_type, LEFT(m.message, 100), m.timestamp
             FROM ugroup_messages m
             JOIN ugroups g ON m.group_id = g.id
             JOIN users s ON m.sender_id = s.id
             ORDER BY m.timestamp DESC LIMIT ? OFFSET ?",
        )
        .bind(count)
        .bind(offset)
        .fetch_all(&self.pool)
        .await?;
        Ok(rows
            .into_iter()
            .map(|r| uchat_model::PreviewGroupMessage {
                id: r.get::<u64, _>(0),
                group_id: r.get::<u32, _>(1),
                group_name: r.get::<String, _>(2),
                sender_id: r.get::<u32, _>(3),
                sender_username: r.get::<String, _>(4),
                message_type: r.get::<String, _>(5).parse().unwrap_or(MessageType::Text),
                message_preview: r.get::<String, _>(6),
                timestamp: r.get::<i64, _>(7),
            })
            .collect())
    }
    async fn get_group_message(
        &self,
        message_id: u64,
    ) -> Result<uchat_model::FullGroupMessage, DBError> {
        let row = sqlx::query(
            "SELECT m.id, m.group_id, g.name, m.sender_id, s.username,
                    m.message_type, m.message, m.timestamp
             FROM ugroup_messages m
             JOIN ugroups g ON m.group_id = g.id
             JOIN users s ON m.sender_id = s.id
             WHERE m.id = ?",
        )
        .bind(message_id)
        .fetch_optional(&self.pool)
        .await?;
        match row {
            Some(r) => Ok(uchat_model::FullGroupMessage {
                id: r.get::<u64, _>(0),
                group_id: r.get::<u32, _>(1),
                group_name: r.get::<String, _>(2),
                sender_id: r.get::<u32, _>(3),
                sender_username: r.get::<String, _>(4),
                message_type: r.get::<String, _>(5).parse().unwrap_or(MessageType::Text),
                message: r.get::<String, _>(6),
                timestamp: r.get::<i64, _>(7),
            }),
            None => Err(DBError::NotFound),
        }
    }
    async fn delete_group_message(&self, message_id: u64) -> Result<u64, DBError> {
        let result = sqlx::query("DELETE FROM ugroup_messages WHERE id = ?")
            .bind(message_id)
            .execute(&self.pool)
            .await?;
        Ok(result.rows_affected())
    }
}
