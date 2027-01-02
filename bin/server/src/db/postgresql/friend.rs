use crate::db::FriendDB;
use crate::db::error::DBError;
use crate::db::postgresql::PgSqlDB;
use uchat_model::{FriendRequestRecord, UserSimpleInfo};

use anyhow::Result;
use async_trait::async_trait;

#[async_trait]
impl FriendDB for PgSqlDB {
    /// 根据user_id🔍好友列表，一般是自己查找自己的好友列表
    async fn get_friends(&self, user_id: u32) -> Result<Vec<UserSimpleInfo>, DBError> {
        let rows = sqlx::query!(
            "
            SELECT
                f.friend_id,
                u.username,
                u.avatar_url
            FROM
                friendships f
            JOIN
                users u
            ON
                f.friend_id = u.id
            WHERE
                f.user_id = $1
            ",
            user_id as i32
        )
        .fetch_all(&self.pool)
        .await?;

        Ok(rows
            .into_iter()
            .map(|r| UserSimpleInfo {
                user_id: r.friend_id as u32,
                username: r.username,
                avatar_url: r.avatar_url.unwrap_or_default(),
            })
            .collect())
    }

    /// 删除好友
    async fn delete_friendship(&self, user_id: u32, friend_id: u32) -> Result<(), DBError> {
        let mut tx = self.pool.begin().await?;

        sqlx::query!(
            "DELETE FROM friendships WHERE user_id = $1 AND friend_id = $2",
            user_id as i32,
            friend_id as i32
        )
        .execute(&mut *tx)
        .await?;

        sqlx::query!(
            "DELETE FROM friendships WHERE user_id = $1 AND friend_id = $2",
            friend_id as i32,
            user_id as i32
        )
        .execute(&mut *tx)
        .await?;

        tx.commit().await?;
        Ok(())
    }

    async fn are_friends(&self, user_id: u32, friend_id: u32) -> Result<bool, DBError> {
        let count: i64 = sqlx::query_scalar(
            "SELECT COUNT(*) FROM friendships WHERE user_id = $1 AND friend_id = $2",
        )
        .bind(user_id as i32)
        .bind(friend_id as i32)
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
            "SELECT 1 FROM friend_requests WHERE from_user_id = $1 AND to_user_id = $2",
        )
        .bind(from_user_id as i32)
        .bind(to_user_id as i32)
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
            "INSERT INTO friend_requests (from_user_id, to_user_id) VALUES ($1, $2)
             ON CONFLICT (from_user_id, to_user_id) DO NOTHING",
        )
        .bind(from_user_id as i32)
        .bind(to_user_id as i32)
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
             FROM friend_requests fr
             JOIN users u ON u.id = fr.from_user_id
             WHERE fr.to_user_id = $1
             ORDER BY fr.created_at DESC",
        )
        .bind(user_id as i32)
        .fetch_all(&self.pool)
        .await?;
        use sqlx::Row;
        Ok(rows
            .into_iter()
            .map(|r| uchat_model::FriendRequestInfo {
                from_user_id: r.get::<i32, _>(0) as u32,
                username: r.get::<String, _>(1),
                avatar_url: r.get::<String, _>(2),
            })
            .collect())
    }

    async fn get_incoming_friend_request_records(
        &self,
        user_id: u32,
    ) -> Result<Vec<FriendRequestRecord>, DBError> {
        let rows = sqlx::query(
            "SELECT fr.from_user_id, u.username, COALESCE(u.avatar_url, '') AS avatar_url,
                    COALESCE((EXTRACT(EPOCH FROM fr.created_at) * 1000)::BIGINT, 0) AS created_at
             FROM friend_requests fr
             JOIN users u ON u.id = fr.from_user_id
             WHERE fr.to_user_id = $1
             ORDER BY fr.created_at DESC",
        )
        .bind(user_id as i32)
        .fetch_all(&self.pool)
        .await?;
        use sqlx::Row;
        Ok(rows
            .into_iter()
            .map(|r| FriendRequestRecord {
                user_id: r.get::<i32, _>(0) as u32,
                username: r.get::<String, _>(1),
                avatar_url: r.get::<String, _>(2),
                direction: "incoming".to_string(),
                status: "pending".to_string(),
                created_at: r.get::<i64, _>(3),
                handled_at: None,
            })
            .collect())
    }

    async fn get_outgoing_friend_request_records(
        &self,
        user_id: u32,
    ) -> Result<Vec<FriendRequestRecord>, DBError> {
        let rows = sqlx::query(
            "SELECT fr.to_user_id, u.username, COALESCE(u.avatar_url, '') AS avatar_url,
                    COALESCE((EXTRACT(EPOCH FROM fr.created_at) * 1000)::BIGINT, 0) AS created_at
             FROM friend_requests fr
             JOIN users u ON u.id = fr.to_user_id
             WHERE fr.from_user_id = $1
             ORDER BY fr.created_at DESC",
        )
        .bind(user_id as i32)
        .fetch_all(&self.pool)
        .await?;
        use sqlx::Row;
        Ok(rows
            .into_iter()
            .map(|r| FriendRequestRecord {
                user_id: r.get::<i32, _>(0) as u32,
                username: r.get::<String, _>(1),
                avatar_url: r.get::<String, _>(2),
                direction: "outgoing".to_string(),
                status: "pending".to_string(),
                created_at: r.get::<i64, _>(3),
                handled_at: None,
            })
            .collect())
    }

    async fn get_friend_request_history(
        &self,
        user_id: u32,
    ) -> Result<Vec<FriendRequestRecord>, DBError> {
        let rows = sqlx::query(
            "SELECT CASE WHEN h.from_user_id = $1 THEN h.to_user_id ELSE h.from_user_id END AS other_id,
                    u.username,
                    COALESCE(u.avatar_url, '') AS avatar_url,
                    CASE WHEN h.from_user_id = $1 THEN 'outgoing' ELSE 'incoming' END AS direction,
                    h.status,
                    COALESCE((EXTRACT(EPOCH FROM h.created_at) * 1000)::BIGINT, 0) AS created_at,
                    COALESCE((EXTRACT(EPOCH FROM h.handled_at) * 1000)::BIGINT, 0) AS handled_at
             FROM friend_request_history h
             JOIN users u ON u.id = CASE WHEN h.from_user_id = $1 THEN h.to_user_id ELSE h.from_user_id END
             WHERE h.from_user_id = $1 OR h.to_user_id = $1
             ORDER BY h.handled_at DESC, h.id DESC
             LIMIT 200",
        )
        .bind(user_id as i32)
        .fetch_all(&self.pool)
        .await?;
        use sqlx::Row;
        Ok(rows
            .into_iter()
            .map(|r| FriendRequestRecord {
                user_id: r.get::<i32, _>(0) as u32,
                username: r.get::<String, _>(1),
                avatar_url: r.get::<String, _>(2),
                direction: r.get::<String, _>(3),
                status: r.get::<String, _>(4),
                created_at: r.get::<i64, _>(5),
                handled_at: Some(r.get::<i64, _>(6)),
            })
            .collect())
    }

    async fn accept_friend_request(&self, user_id: u32, from_user_id: u32) -> Result<(), DBError> {
        let mut tx = self.pool.begin().await?;
        let exists: Option<i32> = sqlx::query_scalar(
            "SELECT 1 FROM friend_requests WHERE from_user_id = $1 AND to_user_id = $2",
        )
        .bind(from_user_id as i32)
        .bind(user_id as i32)
        .fetch_optional(&mut *tx)
        .await?;
        if exists.is_none() {
            return Err(DBError::NotFound);
        }
        sqlx::query(
            "INSERT INTO friend_request_history (from_user_id, to_user_id, status, created_at, handled_at)
             SELECT from_user_id, to_user_id, 'accepted', created_at, CURRENT_TIMESTAMP
             FROM friend_requests WHERE from_user_id = $1 AND to_user_id = $2",
        )
        .bind(from_user_id as i32)
        .bind(user_id as i32)
        .execute(&mut *tx)
        .await?;
        for (a, b) in [(user_id, from_user_id), (from_user_id, user_id)] {
            sqlx::query(
                "INSERT INTO friendships (user_id, friend_id) VALUES ($1, $2)
                 ON CONFLICT (user_id, friend_id) DO NOTHING",
            )
            .bind(a as i32)
            .bind(b as i32)
            .execute(&mut *tx)
            .await?;
        }
        sqlx::query(
            "DELETE FROM friend_requests
             WHERE (from_user_id = $1 AND to_user_id = $2)
                OR (from_user_id = $2 AND to_user_id = $1)",
        )
        .bind(from_user_id as i32)
        .bind(user_id as i32)
        .execute(&mut *tx)
        .await?;
        tx.commit().await?;
        Ok(())
    }
    async fn reject_friend_request(&self, user_id: u32, from_user_id: u32) -> Result<(), DBError> {
        let mut tx = self.pool.begin().await?;
        sqlx::query(
            "INSERT INTO friend_request_history (from_user_id, to_user_id, status, created_at, handled_at)
             SELECT from_user_id, to_user_id, 'rejected', created_at, CURRENT_TIMESTAMP
             FROM friend_requests WHERE from_user_id = $1 AND to_user_id = $2",
        )
        .bind(from_user_id as i32)
        .bind(user_id as i32)
        .execute(&mut *tx)
        .await?;
        sqlx::query("DELETE FROM friend_requests WHERE from_user_id = $1 AND to_user_id = $2")
            .bind(from_user_id as i32)
            .bind(user_id as i32)
            .execute(&mut *tx)
            .await?;
        tx.commit().await?;
        Ok(())
    }
}
