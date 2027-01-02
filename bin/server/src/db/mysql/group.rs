use crate::db::GroupDB;
use crate::db::error::DBError;
use crate::db::mysql::MysqlDB;
use uchat_model::{GroupDetailedInfo, GroupSimpleInfo, UserSimpleInfo};

use anyhow::Result;
use async_trait::async_trait;
use sqlx::Row;

#[async_trait]
impl GroupDB for MysqlDB {
    /// 根据group_id获取群聊详细信息
    async fn get_groupinfo(&self, group_id: u32) -> Result<Option<GroupDetailedInfo>, DBError> {
        let row = sqlx::query(
            "SELECT g.id, g.name,
                    (SELECT COUNT(*) FROM group_members gm WHERE gm.group_id = g.id)
             FROM ugroups g WHERE g.id = ?",
        )
        .bind(group_id)
        .fetch_optional(&self.pool)
        .await?;
        Ok(row.map(|r| GroupDetailedInfo {
            group_id: r.get::<u32, _>(0),
            title: r.get::<String, _>(1),
            announcement: String::new(),
            mute_all: false,
            member_count: r.get::<i64, _>(2).max(0) as u32,
        }))
    }

    async fn get_groups(&self, user_id: u32) -> Result<Vec<GroupSimpleInfo>, DBError> {
        let rows = sqlx::query(
            "SELECT gm.group_id, g.name FROM group_members gm
             JOIN ugroups g ON gm.group_id = g.id WHERE gm.user_id = ?",
        )
        .bind(user_id)
        .fetch_all(&self.pool)
        .await?;
        Ok(rows
            .into_iter()
            .map(|r| GroupSimpleInfo {
                group_id: r.get::<u32, _>(0),
                title: r.get::<String, _>(1),
            })
            .collect())
    }

    async fn get_group_members(&self, group_id: u32) -> Result<Vec<UserSimpleInfo>, DBError> {
        let rows = sqlx::query(
            "SELECT gm.user_id, u.username, u.avatar_url FROM group_members gm
             JOIN users u ON gm.user_id = u.id WHERE gm.group_id = ?",
        )
        .bind(group_id)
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

    async fn create_group(
        &self,
        user_id: u32,
        group_name: &str,
        members: Vec<u32>,
    ) -> Result<u32, DBError> {
        // 创建群组
        let result = sqlx::query("INSERT INTO ugroups (name, creator_id) VALUES (?, ?)")
            .bind(group_name)
            .bind(user_id)
            .execute(&self.pool)
            .await?;

        // 下面的用法可以区分插入失败还是数据表错误
        // let result = match sqlx::query!(
        //     "INSERT INTO ugroups (name, creator_id) VALUES (?, ?)",
        //     group_name,
        //     user_id
        // )
        // .execute(&self.pool)
        // .await
        // {
        //     Ok(res) => res,
        //     Err(_) => return Ok(None),
        // };

        let group_id = result.last_insert_id() as u32;

        // 插入创建者（群主）
        sqlx::query("INSERT INTO group_members (group_id, user_id, role) VALUES (?, ?, 'owner')")
            .bind(group_id)
            .bind(user_id)
            .execute(&self.pool)
            .await?;

        // 排除创建者
        let members_to_add: Vec<u32> = members.into_iter().filter(|&id| id != user_id).collect();

        if !members_to_add.is_empty() {
            let mut builder =
                sqlx::QueryBuilder::new("INSERT INTO group_members (group_id, user_id)");

            builder.push_values(members_to_add.iter(), |mut b, member_id| {
                b.push_bind(group_id).push_bind(*member_id);
            });

            builder.build().execute(&self.pool).await?;
            for member_id in &members_to_add {
                sqlx::query(
                    "UPDATE users SET groups_updated_at = GREATEST(NOW(3), groups_updated_at + INTERVAL 0.001 SECOND) WHERE id = ?",
                )
                .bind(member_id)
                .execute(&self.pool)
                .await?;
            }
        }
        sqlx::query(
            "UPDATE users SET groups_updated_at = GREATEST(NOW(3), groups_updated_at + INTERVAL 0.001 SECOND) WHERE id = ?",
        )
        .bind(user_id)
        .execute(&self.pool)
        .await?;

        Ok(group_id)
    }

    /// 添加群组成员，user_id是发送者的id，group_id是接收者的id
    async fn join_group(&self, user_id: u32, group_id: u32) -> Result<(), DBError> {
        sqlx::query("INSERT INTO group_members (user_id, group_id) VALUES (?, ?)")
            .bind(user_id)
            .bind(group_id)
            .execute(&self.pool)
            .await?;
        sqlx::query(
            "UPDATE users SET groups_updated_at = GREATEST(NOW(3), groups_updated_at + INTERVAL 0.001 SECOND) WHERE id = ?",
        )
        .bind(user_id)
        .execute(&self.pool)
        .await?;
        Ok(())
    }

    async fn leave_group(&self, user_id: u32, group_id: u32) -> Result<(), DBError> {
        sqlx::query("DELETE FROM group_members WHERE user_id = ? AND group_id = ?")
            .bind(user_id)
            .bind(group_id)
            .execute(&self.pool)
            .await?;
        sqlx::query(
            "UPDATE users SET groups_updated_at = GREATEST(NOW(3), groups_updated_at + INTERVAL 0.001 SECOND) WHERE id = ?",
        )
        .bind(user_id)
        .execute(&self.pool)
        .await?;
        Ok(())
    }

    async fn get_group_member_role(
        &self,
        group_id: u32,
        user_id: u32,
    ) -> Result<Option<String>, DBError> {
        let role: Option<String> =
            sqlx::query_scalar("SELECT role FROM group_members WHERE group_id = ? AND user_id = ?")
                .bind(group_id)
                .bind(user_id)
                .fetch_optional(&self.pool)
                .await?;
        Ok(role)
    }
    async fn get_group_members_with_roles(
        &self,
        group_id: u32,
    ) -> Result<Vec<uchat_model::GroupMemberInfo>, DBError> {
        let rows = sqlx::query(
            "SELECT gm.user_id, u.username, COALESCE(u.avatar_url, '') AS avatar_url, gm.role
             FROM group_members gm JOIN users u ON u.id = gm.user_id
             WHERE gm.group_id = ? ORDER BY gm.joined_at, gm.user_id",
        )
        .bind(group_id)
        .fetch_all(&self.pool)
        .await?;
        Ok(rows
            .into_iter()
            .map(|r| uchat_model::GroupMemberInfo {
                user_id: r.get::<u32, _>(0),
                username: r.get::<String, _>(1),
                avatar_url: r.get::<String, _>(2),
                role: r.get::<String, _>(3),
                muted_until: None,
            })
            .collect())
    }
    async fn update_group_name(&self, group_id: u32, title: &str) -> Result<(), DBError> {
        let result = sqlx::query("UPDATE ugroups SET name = ? WHERE id = ?")
            .bind(title)
            .bind(group_id)
            .execute(&self.pool)
            .await?;
        if result.rows_affected() == 0 {
            return Err(DBError::NotFound);
        }
        sqlx::query(
            "UPDATE users SET groups_updated_at = NOW()
             WHERE id IN (SELECT user_id FROM group_members WHERE group_id = ?)",
        )
        .bind(group_id)
        .execute(&self.pool)
        .await?;
        Ok(())
    }
    async fn remove_group_member(&self, group_id: u32, user_id: u32) -> Result<(), DBError> {
        sqlx::query(
            "DELETE FROM group_members WHERE group_id = ? AND user_id = ? AND role != 'owner'",
        )
        .bind(group_id)
        .bind(user_id)
        .execute(&self.pool)
        .await?;
        sqlx::query(
            "UPDATE users SET groups_updated_at = GREATEST(NOW(3), groups_updated_at + INTERVAL 0.001 SECOND) WHERE id = ?",
        )
        .bind(user_id)
        .execute(&self.pool)
        .await?;
        Ok(())
    }
    async fn set_group_member_role(
        &self,
        group_id: u32,
        user_id: u32,
        role: &str,
    ) -> Result<(), DBError> {
        sqlx::query("UPDATE group_members SET role = ? WHERE group_id = ? AND user_id = ?")
            .bind(role)
            .bind(group_id)
            .bind(user_id)
            .execute(&self.pool)
            .await?;
        Ok(())
    }
}
