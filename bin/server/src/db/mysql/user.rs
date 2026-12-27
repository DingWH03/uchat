use super::MysqlDB;
use crate::db::{UserDB, error::DBError};
use anyhow::Result;
use async_trait::async_trait;
use sqlx::{Arguments, Row};
use chrono::NaiveDateTime;
use uchat_model::{
    RoleType, UpdateTimestamps, UserDetailedInfo,
    request::{PatchUserRequest, UpdateUserRequest},
};

#[async_trait]
impl UserDB for MysqlDB {
    /// 查询用户密码和身份
    async fn get_user_password_and_role(
        &self,
        user_id: u32,
    ) -> Result<(String, RoleType), DBError> {
        let row = sqlx::query("SELECT password_hash, role FROM users WHERE id = ?")
            .bind(user_id)
            .fetch_optional(&self.pool)
            .await?;
        match row {
            Some(row) => {
                let password: String = row.get(0);
                let role_str: String = row.get(1);
                let role = role_str.parse::<RoleType>().map_err(|_| {
                    DBError::Other(format!("invalid role: {role_str}"))
                })?;
                Ok((password, role))
            }
            None => Err(DBError::NotFound),
        }
    }

    async fn get_password_hash(&self, id: u32) -> Result<String, DBError> {
        let password: Option<String> =
            sqlx::query_scalar("SELECT password_hash FROM users WHERE id = ?")
                .bind(id)
                .fetch_optional(&self.pool)
                .await?;
        password.ok_or(DBError::NotFound)
    }

    async fn update_password(&self, id: u32, new_password_hash: &str) -> Result<(), DBError> {
        sqlx::query("UPDATE users SET password_hash = ? WHERE id = ?")
            .bind(new_password_hash)
            .bind(id)
            .execute(&self.pool)
            .await?;
        Ok(())
    }

    async fn get_update_timestamps(&self, id: u32) -> Result<UpdateTimestamps, DBError> {
        let row = sqlx::query("SELECT friends_updated_at, groups_updated_at FROM users WHERE id = ?")
            .bind(id)
            .fetch_optional(&self.pool)
            .await?;
        match row {
            Some(row) => {
                let friends: Option<NaiveDateTime> = row.get(0);
                let groups: Option<NaiveDateTime> = row.get(1);
                let friends_ts = friends.ok_or(DBError::NotFound)?.and_utc().timestamp();
                let groups_ts = groups.ok_or(DBError::NotFound)?.and_utc().timestamp();
                Ok(UpdateTimestamps {
                    friends_updated_at: friends_ts,
                    groups_updated_at: groups_ts,
                })
            }
            None => Err(DBError::NotFound),
        }
    }

    async fn new_user(&self, username: &str, password_hash: &str) -> Result<u32, DBError> {
        let result = sqlx::query("INSERT INTO users (username, password_hash) VALUES (?, ?)")
            .bind(username)
            .bind(password_hash)
            .execute(&self.pool)
            .await?;
        Ok(result.last_insert_id() as u32)
    }

    async fn delete_user(&self, id: u32) -> Result<(), DBError> {
        sqlx::query("DELETE FROM users WHERE id = ?")
            .bind(id)
            .execute(&self.pool)
            .await?;
        Ok(())
    }

    async fn update_user_info_full(
        &self,
        id: u32,
        update: UpdateUserRequest,
    ) -> Result<(), DBError> {
        sqlx::query("UPDATE users SET username = ? WHERE id = ?")
            .bind(update.username)
            .bind(id)
            .execute(&self.pool)
            .await?;
        Ok(())
    }

    async fn update_user_info_partial(
        &self,
        id: u32,
        patch: PatchUserRequest,
    ) -> Result<(), DBError> {
        let mut sql = String::from("UPDATE users SET ");
        let mut sets = Vec::new();
        let mut args = sqlx::mysql::MySqlArguments::default();

        if let Some(username) = patch.username {
            sets.push("username = ?");
            let _ = args.add(username);
        }

        if sets.is_empty() {
            // 没有要更新的字段
            return Ok(());
        }

        sql.push_str(&sets.join(", "));
        sql.push_str(" WHERE id = ?");
        let _ = args.add(id);

        sqlx::query_with(&sql, args).execute(&self.pool).await?;

        Ok(())
    }

    /// 更新用户头像
    async fn update_user_avatar(&self, id: u32, avatar_url: &str) -> Result<(), DBError> {
        sqlx::query("UPDATE users SET avatar_url = ? WHERE id = ?")
            .bind(avatar_url)
            .bind(id)
            .execute(&self.pool)
            .await?;
        Ok(())
    }

    async fn get_userinfo(&self, id: u32) -> Result<Option<UserDetailedInfo>, DBError> {
        let row = sqlx::query("SELECT id, username, role, avatar_url FROM users WHERE id = ?")
            .bind(id)
            .fetch_optional(&self.pool)
            .await?;
        match row {
            Some(row) => {
                let role_str: String = row.get(2);
                let role = role_str.parse::<RoleType>().map_err(|_| {
                    DBError::Other(format!("invalid role: {role_str}"))
                })?;
                Ok(Some(UserDetailedInfo {
                    user_id: row.get(0),
                    username: row.get(1),
                    role,
                    avatar_url: row.get(3),
                }))
            }
            None => Ok(None),
        }
    }

    async fn bump_contacts_for_profile_update(&self, id: u32) -> Result<(), DBError> {
        sqlx::query(
            "UPDATE users SET friends_updated_at = NOW()
             WHERE id IN (SELECT friend_id FROM friendships WHERE user_id = ?)",
        )
        .bind(id)
        .execute(&self.pool)
        .await?;
        sqlx::query(
            "UPDATE users SET groups_updated_at = NOW()
             WHERE id IN (
                SELECT DISTINCT gm2.user_id
                FROM group_members gm1
                JOIN group_members gm2 ON gm1.group_id = gm2.group_id
                WHERE gm1.user_id = ?
             )",
        )
        .bind(id)
        .execute(&self.pool)
        .await?;
        Ok(())
    }
}
