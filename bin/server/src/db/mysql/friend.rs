use crate::db::FriendDB;
use crate::db::error::DBError;
use crate::db::mysql::MysqlDB;
use uchat_model::UserSimpleInfo;

use anyhow::Result;
use async_trait::async_trait;
use sqlx::Row;

#[async_trait]
impl FriendDB for MysqlDB {
    async fn get_friends(&self, user_id: u32) -> Result<Vec<UserSimpleInfo>, DBError> {
        let rows = sqlx::query(
            "SELECT f.friend_id, u.username, u.avatar_url
             FROM friendships f JOIN users u ON f.friend_id = u.id
             WHERE f.user_id = ?",
        )
        .bind(user_id)
        .fetch_all(&self.pool)
        .await?;
        Ok(rows
            .into_iter()
            .map(|r| UserSimpleInfo {
                user_id: r.get::<u32, _>(0),
                username: r.get::<String, _>(1),
                avatar_url: r.get::<Option<String>, _>(2).unwrap_or_default(),
            })
            .collect())
    }

    async fn delete_friendship(&self, user_id: u32, friend_id: u32) -> Result<(), DBError> {
        let mut tx = self.pool.begin().await?;
        for (a, b) in [(user_id, friend_id), (friend_id, user_id)] {
            sqlx::query("DELETE FROM friendships WHERE user_id = ? AND friend_id = ?")
                .bind(a)
                .bind(b)
                .execute(&mut *tx)
                .await?;
        }
        sqlx::query(
            "UPDATE users SET friends_updated_at = GREATEST(NOW(3), friends_updated_at + INTERVAL 0.001 SECOND)
             WHERE id IN (?, ?)",
        )
        .bind(user_id)
        .bind(friend_id)
        .execute(&mut *tx)
        .await?;
        tx.commit().await?;
        Ok(())
    }

    async fn are_friends(&self, user_id: u32, friend_id: u32) -> Result<bool, DBError> {
        let count: i64 = sqlx::query_scalar(
            "SELECT COUNT(*) FROM friendships WHERE user_id = ? AND friend_id = ?",
        )
        .bind(user_id)
        .bind(friend_id)
        .fetch_one(&self.pool)
        .await?;
        Ok(count > 0)
    }

    async fn has_friend_request(
        &self,
        from_user_id: u32,
        to_user_id: u32,
    ) -> Result<bool, DBError> {
        let exists: Option<i32> = sqlx::query_scalar(
            "SELECT 1 FROM friend_requests WHERE from_user_id = ? AND to_user_id = ?",
        )
        .bind(from_user_id)
        .bind(to_user_id)
        .fetch_optional(&self.pool)
        .await?;
        Ok(exists.is_some())
    }

    async fn create_friend_request(
        &self,
        from_user_id: u32,
        to_user_id: u32,
    ) -> Result<(), DBError> {
        sqlx::query(
            "INSERT INTO friend_requests (from_user_id, to_user_id) VALUES (?, ?)
             ON DUPLICATE KEY UPDATE from_user_id = VALUES(from_user_id)",
        )
        .bind(from_user_id)
        .bind(to_user_id)
        .execute(&self.pool)
        .await?;
        Ok(())
    }

    async fn get_friend_requests(
        &self,
        user_id: u32,
    ) -> Result<Vec<uchat_model::FriendRequestInfo>, DBError> {
        let rows = sqlx::query(
            "SELECT fr.from_user_id, u.username, COALESCE(u.avatar_url, '') AS avatar_url
             FROM friend_requests fr JOIN users u ON u.id = fr.from_user_id
             WHERE fr.to_user_id = ? ORDER BY fr.created_at DESC",
        )
        .bind(user_id)
        .fetch_all(&self.pool)
        .await?;
        Ok(rows
            .into_iter()
            .map(|r| uchat_model::FriendRequestInfo {
                from_user_id: r.get::<u32, _>(0),
                username: r.get::<String, _>(1),
                avatar_url: r.get::<String, _>(2),
            })
            .collect())
    }

    async fn accept_friend_request(&self, user_id: u32, from_user_id: u32) -> Result<(), DBError> {
        let mut tx = self.pool.begin().await?;
        let exists: Option<i32> = sqlx::query_scalar(
            "SELECT 1 FROM friend_requests WHERE from_user_id = ? AND to_user_id = ?",
        )
        .bind(from_user_id)
        .bind(user_id)
        .fetch_optional(&mut *tx)
        .await?;
        if exists.is_none() {
            return Err(DBError::NotFound);
        }
        for (a, b) in [(user_id, from_user_id), (from_user_id, user_id)] {
            sqlx::query(
                "INSERT INTO friendships (user_id, friend_id) VALUES (?, ?)
                 ON DUPLICATE KEY UPDATE user_id = VALUES(user_id)",
            )
            .bind(a)
            .bind(b)
            .execute(&mut *tx)
            .await?;
        }
        sqlx::query(
            "DELETE FROM friend_requests
             WHERE (from_user_id = ? AND to_user_id = ?)
                OR (from_user_id = ? AND to_user_id = ?)",
        )
        .bind(from_user_id)
        .bind(user_id)
        .bind(user_id)
        .bind(from_user_id)
        .execute(&mut *tx)
        .await?;
        sqlx::query(
            "UPDATE users SET friends_updated_at = GREATEST(NOW(3), friends_updated_at + INTERVAL 0.001 SECOND)
             WHERE id IN (?, ?)",
        )
        .bind(user_id)
        .bind(from_user_id)
        .execute(&mut *tx)
        .await?;
        tx.commit().await?;
        Ok(())
    }

    async fn reject_friend_request(&self, user_id: u32, from_user_id: u32) -> Result<(), DBError> {
        sqlx::query("DELETE FROM friend_requests WHERE from_user_id = ? AND to_user_id = ?")
            .bind(from_user_id)
            .bind(user_id)
            .execute(&self.pool)
            .await?;
        Ok(())
    }
}
