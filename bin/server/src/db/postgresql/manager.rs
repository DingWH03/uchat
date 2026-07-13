use super::PgSqlDB;
use crate::db::{ManagerDB, error::DBError};
use anyhow::Result;
use async_trait::async_trait;
use uchat_model::{FullPrivateMessage, ManagerUserSimpleInfo, MessageType, PreviewPrivateMessage, RoleType};

#[async_trait]
impl ManagerDB for PgSqlDB {
    async fn get_user_count(&self) -> Result<u32, DBError> {
        let row = sqlx::query!("SELECT COUNT(id) as count FROM users")
            .fetch_one(&self.pool)
            .await?;
        Ok(row.count.unwrap_or(0) as u32)
    }

    async fn get_all_user(&self) -> Result<Vec<ManagerUserSimpleInfo>, DBError> {
        let rows = sqlx::query!(
            r#"
            SELECT id, username, role as "role: RoleType"
            FROM users
            "#
        )
        .fetch_all(&self.pool)
        .await?;

        Ok(rows
            .into_iter()
            .map(|r| ManagerUserSimpleInfo {
                user_id: r.id as u32,
                username: r.username,
                role: r.role,
            })
            .collect())
    }

    async fn change_user_role(&self, userid: u32, role: RoleType) -> Result<(), DBError> {
        sqlx::query!(
            r#"
            UPDATE users
            SET role = $1
            WHERE id = $2
            "#,
            role as RoleType,
            userid as i32
        )
        .execute(&self.pool)
        .await?;
        Ok(())
    }

    async fn get_recent_messages(
        &self,
        count: u32,
        offset: u32,
    ) -> Result<Vec<PreviewPrivateMessage>, DBError> {
        let rows = sqlx::query!(
            r#"
            SELECT
                id as "id!",
                sender_id as "sender_id!",
                sender_username as "sender_username!",
                receiver_id as "receiver_id!",
                receiver_username as "receiver_username!",
                message_type as "message_type!: MessageType",
                message_preview as "message_preview!",
                timestamp as "timestamp!"
            FROM recent_private_messages_view
            ORDER BY timestamp DESC
            LIMIT $1 OFFSET $2
            "#,
            count as i64,
            offset as i64
        )
        .fetch_all(&self.pool)
        .await?;

        Ok(rows
            .into_iter()
            .map(|r| PreviewPrivateMessage {
                id: r.id as u64,
                sender_id: r.sender_id as u32,
                sender_username: r.sender_username,
                receiver_id: r.receiver_id as u32,
                receiver_username: r.receiver_username,
                message_type: r.message_type,
                message_preview: r.message_preview,
                timestamp: r.timestamp,
            })
            .collect())
    }

    async fn get_user_recent_messages(
        &self,
        count: u32,
        offset: u32,
        user_id: u32,
    ) -> Result<Vec<PreviewPrivateMessage>, DBError> {
        let rows = sqlx::query!(
            r#"
            SELECT
                id as "id!",
                sender_id as "sender_id!",
                sender_username as "sender_username!",
                receiver_id as "receiver_id!",
                receiver_username as "receiver_username!",
                message_type as "message_type!: MessageType",
                message_preview as "message_preview!",
                timestamp as "timestamp!"
            FROM recent_private_messages_view
            WHERE sender_id = $1 OR receiver_id = $1
            ORDER BY timestamp DESC
            LIMIT $2 OFFSET $3
            "#,
            user_id as i32,
            count as i64,
            offset as i64
        )
        .fetch_all(&self.pool)
        .await?;

        Ok(rows
            .into_iter()
            .map(|r| PreviewPrivateMessage {
                id: r.id as u64,
                sender_id: r.sender_id as u32,
                sender_username: r.sender_username,
                receiver_id: r.receiver_id as u32,
                receiver_username: r.receiver_username,
                message_type: r.message_type,
                message_preview: r.message_preview,
                timestamp: r.timestamp,
            })
            .collect())
    }

    async fn delete_private_message(&self, message_id: u64) -> Result<u64, DBError> {
        let result = sqlx::query!("DELETE FROM messages WHERE id = $1", message_id as i64)
            .execute(&self.pool)
            .await?;

        Ok(result.rows_affected())
    }

    async fn get_private_message(&self, message_id: u64) -> Result<FullPrivateMessage, DBError> {
        let row = sqlx::query!(
            r#"
            SELECT
                m.id as "id!",
                m.sender_id as "sender_id!",
                s.username AS "sender_username!",
                m.receiver_id as "receiver_id!",
                r.username AS "receiver_username!",
                m.message_type as "message_type: MessageType",
                m.message as "message!",
                m.timestamp as "timestamp!"
            FROM messages m
            JOIN users s ON m.sender_id = s.id
            JOIN users r ON m.receiver_id = r.id
            WHERE m.id = $1
            "#,
            message_id as i64
        )
        .fetch_optional(&self.pool)
        .await?;

        match row {
            Some(row) => Ok(FullPrivateMessage {
                id: row.id as u64,
                sender_id: row.sender_id as u32,
                sender_username: row.sender_username,
                receiver_id: row.receiver_id as u32,
                receiver_username: row.receiver_username,
                message_type: row.message_type,
                message: row.message,
                timestamp: row.timestamp,
            }),
            None => Err(DBError::NotFound),
        }
    }
}
