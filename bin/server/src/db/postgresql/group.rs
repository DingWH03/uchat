use crate::db::GroupDB;
use crate::db::error::DBError;
use crate::db::postgresql::PgSqlDB;
use uchat_model::{
    GroupDetailedInfo, GroupFileInfo, GroupJoinRequestInfo, GroupSimpleInfo, UserSimpleInfo,
};

use anyhow::Result;
use async_trait::async_trait;

#[async_trait]
impl GroupDB for PgSqlDB {
    /// 根据group_id获取群聊详细信息
    async fn get_groupinfo(&self, group_id: u32) -> Result<Option<GroupDetailedInfo>, DBError> {
        let row: Option<(i32, String, String, bool, i64)> = sqlx::query_as(
            "SELECT g.id, g.name, COALESCE(g.announcement, ''), g.mute_all,
                    (SELECT COUNT(*) FROM group_members gm WHERE gm.group_id = g.id)::BIGINT
             FROM ugroups g WHERE g.id = $1",
        )
        .bind(group_id as i32)
        .fetch_optional(&self.pool)
        .await?;
        Ok(row.map(
            |(id, title, announcement, mute_all, member_count)| GroupDetailedInfo {
                group_id: id as u32,
                title,
                announcement,
                mute_all,
                member_count: member_count.max(0) as u32,
            },
        ))
    }

    /// 根据user_id🔍群组列表，一般是自己查找自己的群组列表
    async fn get_groups(&self, user_id: u32) -> Result<Vec<GroupSimpleInfo>, DBError> {
        let rows = sqlx::query!(
            "
            SELECT
                gm.group_id,
                g.name AS title
            FROM
                group_members gm
            JOIN
                ugroups g
            ON
                gm.group_id = g.id
            WHERE
                gm.user_id = $1
            ",
            user_id as i32
        )
        .fetch_all(&self.pool)
        .await?;

        Ok(rows
            .into_iter()
            .map(|r| GroupSimpleInfo {
                group_id: r.group_id as u32,
                title: r.title,
            })
            .collect())
    }

    /// 根据group_id🔍群组成员列表
    async fn get_group_members(&self, group_id: u32) -> Result<Vec<UserSimpleInfo>, DBError> {
        let rows = sqlx::query!(
            "
            SELECT
                gm.user_id,
                u.username,
                u.avatar_url
            FROM
                group_members gm
            JOIN
                users u
            ON
                gm.user_id = u.id
            WHERE
                gm.group_id = $1
            ",
            group_id as i32
        )
        .fetch_all(&self.pool)
        .await?;

        Ok(rows
            .into_iter()
            .map(|r| UserSimpleInfo {
                user_id: r.user_id as u32,
                username: r.username,
                avatar_url: r.avatar_url.unwrap_or_default(),
            })
            .collect())
    }

    async fn create_group(
        &self,
        user_id: u32,
        group_name: &str,
        members: Vec<u32>,
    ) -> Result<u32, DBError> {
        let rec: (i32,) =
            sqlx::query_as("INSERT INTO ugroups (name, creator_id) VALUES ($1, $2) RETURNING id")
                .bind(group_name)
                .bind(user_id as i32)
                .fetch_one(&self.pool)
                .await?;

        let group_id = rec.0 as u32;

        sqlx::query("INSERT INTO group_members (group_id, user_id, role) VALUES ($1, $2, 'owner')")
            .bind(group_id as i32)
            .bind(user_id as i32)
            .execute(&self.pool)
            .await?;

        let members_to_add: Vec<u32> = members.into_iter().filter(|&id| id != user_id).collect();

        if !members_to_add.is_empty() {
            let mut builder = sqlx::QueryBuilder::<sqlx::Postgres>::new(
                "INSERT INTO group_members (group_id, user_id)",
            );

            builder.push_values(members_to_add.iter(), |mut b, member_id| {
                b.push_bind(group_id as i32).push_bind(*member_id as i32);
            });

            builder.build().execute(&self.pool).await?;
        }

        Ok(group_id)
    }

    /// 添加群组成员
    async fn join_group(&self, user_id: u32, group_id: u32) -> Result<(), DBError> {
        sqlx::query!(
            "INSERT INTO group_members (user_id, group_id) VALUES ($1, $2)",
            user_id as i32,
            group_id as i32
        )
        .execute(&self.pool)
        .await?;

        Ok(())
    }

    /// 退出群聊
    async fn leave_group(&self, user_id: u32, group_id: u32) -> Result<(), DBError> {
        sqlx::query!(
            "DELETE FROM group_members WHERE user_id = $1 AND group_id = $2",
            user_id as i32,
            group_id as i32
        )
        .execute(&self.pool)
        .await?;

        Ok(())
    }

    async fn get_group_member_role(
        &self,
        group_id: u32,
        user_id: u32,
    ) -> Result<Option<String>, DBError> {
        let role: Option<String> = sqlx::query_scalar(
            "SELECT role FROM group_members WHERE group_id = $1 AND user_id = $2",
        )
        .bind(group_id as i32)
        .bind(user_id as i32)
        .fetch_optional(&self.pool)
        .await?;
        Ok(role)
    }
    async fn get_group_members_with_roles(
        &self,
        group_id: u32,
    ) -> Result<Vec<uchat_model::GroupMemberInfo>, DBError> {
        let rows = sqlx::query(
            "SELECT gm.user_id, u.username, COALESCE(u.avatar_url, '') AS avatar_url, gm.role,
                    gm.muted_until
             FROM group_members gm JOIN users u ON u.id = gm.user_id
             WHERE gm.group_id = $1 ORDER BY gm.joined_at, gm.user_id",
        )
        .bind(group_id as i32)
        .fetch_all(&self.pool)
        .await?;
        use sqlx::Row;
        let now = chrono::Utc::now().timestamp_millis();
        Ok(rows
            .into_iter()
            .map(|r| {
                let muted_until = r.get::<Option<i64>, _>(4).filter(|until| *until > now);
                uchat_model::GroupMemberInfo {
                    user_id: r.get::<i32, _>(0) as u32,
                    username: r.get::<String, _>(1),
                    avatar_url: r.get::<String, _>(2),
                    role: r.get::<String, _>(3),
                    muted_until,
                }
            })
            .collect())
    }
    async fn update_group_name(&self, group_id: u32, title: &str) -> Result<(), DBError> {
        let result = sqlx::query("UPDATE ugroups SET name = $1 WHERE id = $2")
            .bind(title)
            .bind(group_id as i32)
            .execute(&self.pool)
            .await?;
        if result.rows_affected() == 0 {
            return Err(DBError::NotFound);
        }
        sqlx::query(
            "UPDATE users SET groups_updated_at = NOW()
             WHERE id IN (SELECT user_id FROM group_members WHERE group_id = $1)",
        )
        .bind(group_id as i32)
        .execute(&self.pool)
        .await?;
        Ok(())
    }
    async fn remove_group_member(&self, group_id: u32, user_id: u32) -> Result<(), DBError> {
        sqlx::query(
            "DELETE FROM group_members WHERE group_id = $1 AND user_id = $2 AND role != 'owner'",
        )
        .bind(group_id as i32)
        .bind(user_id as i32)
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
        sqlx::query("UPDATE group_members SET role = $1 WHERE group_id = $2 AND user_id = $3")
            .bind(role)
            .bind(group_id as i32)
            .bind(user_id as i32)
            .execute(&self.pool)
            .await?;
        Ok(())
    }

    async fn update_group_announcement(
        &self,
        group_id: u32,
        announcement: &str,
    ) -> Result<(), DBError> {
        let result = sqlx::query("UPDATE ugroups SET announcement = $1 WHERE id = $2")
            .bind(announcement)
            .bind(group_id as i32)
            .execute(&self.pool)
            .await?;
        if result.rows_affected() == 0 {
            return Err(DBError::NotFound);
        }
        sqlx::query(
            "UPDATE users SET groups_updated_at = NOW()
             WHERE id IN (SELECT user_id FROM group_members WHERE group_id = $1)",
        )
        .bind(group_id as i32)
        .execute(&self.pool)
        .await?;
        Ok(())
    }

    async fn create_group_join_request(&self, group_id: u32, user_id: u32) -> Result<(), DBError> {
        sqlx::query(
            "INSERT INTO group_join_requests (group_id, user_id)
             VALUES ($1, $2)
             ON CONFLICT (group_id, user_id) DO NOTHING",
        )
        .bind(group_id as i32)
        .bind(user_id as i32)
        .execute(&self.pool)
        .await?;
        Ok(())
    }

    async fn get_group_join_requests(
        &self,
        group_id: u32,
    ) -> Result<Vec<GroupJoinRequestInfo>, DBError> {
        let rows = sqlx::query(
            "SELECT r.user_id, u.username, COALESCE(u.avatar_url, ''),
                    COALESCE((EXTRACT(EPOCH FROM r.created_at) * 1000)::bigint, 0)
             FROM group_join_requests r
             JOIN users u ON u.id = r.user_id
             WHERE r.group_id = $1
             ORDER BY r.created_at ASC, r.user_id ASC",
        )
        .bind(group_id as i32)
        .fetch_all(&self.pool)
        .await?;
        use sqlx::Row;
        Ok(rows
            .into_iter()
            .map(|r| GroupJoinRequestInfo {
                user_id: r.get::<i32, _>(0) as u32,
                username: r.get::<String, _>(1),
                avatar_url: r.get::<String, _>(2),
                created_at: r.get::<i64, _>(3),
            })
            .collect())
    }

    async fn review_group_join_request(
        &self,
        group_id: u32,
        user_id: u32,
        approve: bool,
    ) -> Result<(), DBError> {
        let mut tx = self.pool.begin().await?;
        let removed =
            sqlx::query("DELETE FROM group_join_requests WHERE group_id = $1 AND user_id = $2")
                .bind(group_id as i32)
                .bind(user_id as i32)
                .execute(&mut *tx)
                .await?;
        if removed.rows_affected() == 0 {
            tx.rollback().await?;
            return Err(DBError::NotFound);
        }
        if approve {
            sqlx::query(
                "INSERT INTO group_members (group_id, user_id, role)
                 VALUES ($1, $2, 'member')
                 ON CONFLICT (group_id, user_id) DO NOTHING",
            )
            .bind(group_id as i32)
            .bind(user_id as i32)
            .execute(&mut *tx)
            .await?;
        }
        tx.commit().await?;
        Ok(())
    }

    async fn set_group_mute_all(&self, group_id: u32, muted: bool) -> Result<(), DBError> {
        let result = sqlx::query("UPDATE ugroups SET mute_all = $1 WHERE id = $2")
            .bind(muted)
            .bind(group_id as i32)
            .execute(&self.pool)
            .await?;
        if result.rows_affected() == 0 {
            return Err(DBError::NotFound);
        }
        Ok(())
    }

    async fn set_group_member_mute(
        &self,
        group_id: u32,
        user_id: u32,
        muted_until: Option<i64>,
    ) -> Result<(), DBError> {
        let result = sqlx::query(
            "UPDATE group_members SET muted_until = $1 WHERE group_id = $2 AND user_id = $3",
        )
        .bind(muted_until)
        .bind(group_id as i32)
        .bind(user_id as i32)
        .execute(&self.pool)
        .await?;
        if result.rows_affected() == 0 {
            return Err(DBError::NotFound);
        }
        Ok(())
    }

    async fn get_group_member_mute(
        &self,
        group_id: u32,
        user_id: u32,
    ) -> Result<Option<Option<i64>>, DBError> {
        let row: Option<(Option<i64>,)> = sqlx::query_as(
            "SELECT muted_until FROM group_members WHERE group_id = $1 AND user_id = $2",
        )
        .bind(group_id as i32)
        .bind(user_id as i32)
        .fetch_optional(&self.pool)
        .await?;
        Ok(row.map(|(muted_until,)| muted_until))
    }

    async fn get_group_files(
        &self,
        group_id: u32,
        before_ts: Option<i64>,
        before_id: Option<u64>,
        limit: u32,
    ) -> Result<Vec<GroupFileInfo>, DBError> {
        let cursor_id = before_id.and_then(|v| i64::try_from(v).ok());
        let rows = sqlx::query(
            "SELECT m.id, m.group_id, m.sender_id, u.username, m.message_type::text,
                    m.message, m.timestamp
             FROM ugroup_messages m
             JOIN users u ON u.id = m.sender_id
             WHERE m.group_id = $1 AND m.message_type <> 'text' AND NOT m.recalled
               AND ($2::bigint IS NULL OR m.timestamp < $2
                    OR (m.timestamp = $2 AND m.id < COALESCE($3::bigint, 9223372036854775807)))
             ORDER BY m.timestamp DESC, m.id DESC
             LIMIT $4",
        )
        .bind(group_id as i32)
        .bind(before_ts)
        .bind(cursor_id)
        .bind(limit.clamp(1, 100) as i64)
        .fetch_all(&self.pool)
        .await?;
        use sqlx::Row;
        Ok(rows
            .into_iter()
            .map(|r| {
                let type_str: String = r.get(4);
                let url: String = r.get(5);
                let file_name = url
                    .rsplit('/')
                    .next()
                    .unwrap_or(&url)
                    .split('?')
                    .next()
                    .unwrap_or("file")
                    .to_string();
                GroupFileInfo {
                    message_id: r.get::<i64, _>(0) as u64,
                    group_id: r.get::<i32, _>(1) as u32,
                    sender_id: r.get::<i32, _>(2) as u32,
                    sender_username: r.get::<String, _>(3),
                    message_type: type_str.parse().unwrap_or(uchat_model::MessageType::File),
                    url,
                    file_name,
                    timestamp: r.get::<i64, _>(6),
                }
            })
            .collect())
    }
}
