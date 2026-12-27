use super::PgSqlDB;
use crate::db::{UserDB, error::DBError};
use anyhow::Result;
use async_trait::async_trait;
use sqlx::Arguments;
use uchat_model::{
    RoleType, UpdateTimestamps, UserDetailedInfo,
    request::{PatchUserRequest, UpdateUserRequest},
};

#[async_trait]
impl UserDB for PgSqlDB {
    /// 查询用户密码和身份
    async fn get_user_password_and_role(
        &self,
        user_id: u32,
    ) -> Result<(String, RoleType), DBError> {
        let row = sqlx::query!(
            r#"
            SELECT password_hash, role as "role: RoleType"
            FROM users
            WHERE id = $1
            "#,
            user_id as i32
        )
        .fetch_optional(&self.pool)
        .await?;

        if let Some(row) = row {
            Ok((row.password_hash, row.role))
        } else {
            Err(DBError::NotFound)
        }
    }

    /// 查询用户密码哈希
    async fn get_password_hash(&self, id: u32) -> Result<String, DBError> {
        let row = sqlx::query!("SELECT password_hash FROM users WHERE id = $1", id as i32)
            .fetch_optional(&self.pool)
            .await?;

        if let Some(row) = row {
            Ok(row.password_hash)
        } else {
            Err(DBError::NotFound)
        }
    }

    /// 更新用户密码
    async fn update_password(&self, id: u32, new_password_hash: &str) -> Result<(), DBError> {
        sqlx::query!(
            "UPDATE users SET password_hash = $1 WHERE id = $2",
            new_password_hash,
            id as i32
        )
        .execute(&self.pool)
        .await?;

        Ok(())
    }

    /// 获取用户的好友和群组更新时间（返回时间戳，单位：秒）
    async fn get_update_timestamps(&self, id: u32) -> Result<UpdateTimestamps, DBError> {
        let row = sqlx::query!(
            "SELECT friends_updated_at, groups_updated_at FROM users WHERE id = $1",
            id as i32
        )
        .fetch_optional(&self.pool)
        .await?;

        if let Some(row) = row {
            let friends_ts = row
                .friends_updated_at
                .ok_or(DBError::NotFound)?
                .and_utc()
                .timestamp();
            let groups_ts = row
                .groups_updated_at
                .ok_or(DBError::NotFound)?
                .and_utc()
                .timestamp();
            Ok(UpdateTimestamps {
                friends_updated_at: friends_ts,
                groups_updated_at: groups_ts,
            })
        } else {
            Err(DBError::NotFound)
        }
    }

    /// 创建新用户
    async fn new_user(&self, username: &str, password_hash: &str) -> Result<u32, DBError> {
        let row = sqlx::query!(
            "INSERT INTO users (username, password_hash) VALUES ($1, $2) RETURNING id",
            username,
            password_hash
        )
        .fetch_one(&self.pool)
        .await?;

        Ok(row.id as u32)
    }

    /// 删除用户
    async fn delete_user(&self, id: u32) -> Result<(), DBError> {
        sqlx::query!("DELETE FROM users WHERE id = $1", id as i32)
            .execute(&self.pool)
            .await?;

        Ok(())
    }

    /// 完整更新用户信息
    async fn update_user_info_full(
        &self,
        id: u32,
        update: UpdateUserRequest,
    ) -> Result<(), DBError> {
        sqlx::query!(
            "UPDATE users SET username = $1 WHERE id = $2",
            update.username,
            id as i32
        )
        .execute(&self.pool)
        .await?;

        Ok(())
    }

    /// 部分更新用户信息
    async fn update_user_info_partial(
        &self,
        id: u32,
        patch: PatchUserRequest,
    ) -> Result<(), DBError> {
        let mut sql = String::from("UPDATE users SET ");
        let mut sets = Vec::new();
        let mut args = sqlx::postgres::PgArguments::default();
        let mut param_index = 1;

        if let Some(username) = patch.username {
            sets.push(format!("username = ${}", param_index));
            args.add(username);
            param_index += 1;
        }

        if sets.is_empty() {
            return Ok(());
        }

        sql.push_str(&sets.join(", "));
        sql.push_str(&format!(" WHERE id = ${}", param_index));
        args.add(id as i32);

        sqlx::query_with(&sql, args).execute(&self.pool).await?;

        Ok(())
    }

    /// 更新用户头像
    async fn update_user_avatar(&self, id: u32, avatar_url: &str) -> Result<(), DBError> {
        sqlx::query!(
            "UPDATE users SET avatar_url = $1 WHERE id = $2",
            avatar_url,
            id as i32
        )
        .execute(&self.pool)
        .await?;

        Ok(())
    }

    /// 根据id查找用户详细信息
    async fn get_userinfo(&self, id: u32) -> Result<Option<UserDetailedInfo>, DBError> {
        let row = sqlx::query!(
            r#"
            SELECT id, username, role as "role: RoleType", avatar_url
            FROM users
            WHERE id = $1
            "#,
            id as i32
        )
        .fetch_optional(&self.pool)
        .await?;

        Ok(row.map(|r| UserDetailedInfo {
            user_id: r.id as u32,
            username: r.username,
            role: r.role,
            avatar_url: r.avatar_url,
        }))
    }

    async fn bump_contacts_for_profile_update(&self, id: u32) -> Result<(), DBError> {
        sqlx::query(
            "UPDATE users SET friends_updated_at = NOW()
             WHERE id IN (SELECT friend_id FROM friendships WHERE user_id = $1)",
        )
        .bind(id as i32)
        .execute(&self.pool)
        .await?;
        sqlx::query(
            "UPDATE users SET groups_updated_at = NOW()
             WHERE id IN (
                SELECT DISTINCT gm2.user_id
                FROM group_members gm1
                JOIN group_members gm2 ON gm1.group_id = gm2.group_id
                WHERE gm1.user_id = $1
             )",
        )
        .bind(id as i32)
        .execute(&self.pool)
        .await?;
        Ok(())
    }
}
