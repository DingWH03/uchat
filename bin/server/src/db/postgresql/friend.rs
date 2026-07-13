use crate::db::FriendDB;
use crate::db::error::DBError;
use crate::db::postgresql::PgSqlDB;
use uchat_model::UserSimpleInfo;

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

    /// 添加好友，user_id是发送者的id，friend_id是接收者的id
    async fn add_friend(&self, user_id: u32, friend_id: u32) -> Result<(), DBError> {
        let mut tx = self.pool.begin().await?;

        sqlx::query!(
            "INSERT INTO friendships (user_id, friend_id) VALUES ($1, $2)",
            user_id as i32,
            friend_id as i32
        )
        .execute(&mut *tx)
        .await?;

        sqlx::query!(
            "INSERT INTO friendships (user_id, friend_id) VALUES ($1, $2)",
            friend_id as i32,
            user_id as i32
        )
        .execute(&mut *tx)
        .await?;

        tx.commit().await?;
        Ok(())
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
}
