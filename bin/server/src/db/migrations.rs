use anyhow::{Context, Result};
use log::info;

#[cfg_attr(not(feature = "postgres"), allow(dead_code))]
const POSTGRES_MIGRATIONS: &[(i32, &str, &str)] = &[
    (
        1,
        "base",
        include_str!("../../migrations/postgres/0001_base.sql"),
    ),
    (
        2,
        "social_media",
        include_str!("../../migrations/postgres/0002_social_media.sql"),
    ),
    (
        3,
        "contact_timestamp_ms",
        include_str!("../../migrations/postgres/0003_contact_timestamp_ms.sql"),
    ),
];

#[cfg_attr(not(feature = "mysql"), allow(dead_code))]
const MYSQL_MIGRATIONS: &[(i32, &str, &str)] = &[
    (
        1,
        "base",
        include_str!("../../migrations/mysql/0001_base.sql"),
    ),
    (
        2,
        "social_media",
        include_str!("../../migrations/mysql/0002_social_media.sql"),
    ),
    (
        3,
        "contact_timestamp_ms",
        include_str!("../../migrations/mysql/0003_contact_timestamp_ms.sql"),
    ),
];

#[cfg(feature = "postgres")]
pub async fn run_postgres(pool: &sqlx::PgPool) -> Result<()> {
    sqlx::raw_sql(
        "CREATE TABLE IF NOT EXISTS _uchat_migrations (
            version INTEGER PRIMARY KEY,
            name TEXT NOT NULL,
            applied_at TIMESTAMP NOT NULL DEFAULT CURRENT_TIMESTAMP
        )",
    )
    .execute(pool)
    .await
    .context("创建迁移记录表失败")?;

    for (version, name, sql) in POSTGRES_MIGRATIONS {
        let applied: Option<i32> =
            sqlx::query_scalar("SELECT version FROM _uchat_migrations WHERE version = $1")
                .bind(*version)
                .fetch_optional(pool)
                .await?;
        if applied.is_some() {
            continue;
        }
        info!("应用数据库迁移 {}-{}", version, name);
        sqlx::raw_sql(sql)
            .execute(pool)
            .await
            .with_context(|| format!("执行 PostgreSQL 迁移 {}-{} 失败", version, name))?;
        sqlx::query("INSERT INTO _uchat_migrations (version, name) VALUES ($1, $2)")
            .bind(*version)
            .bind(*name)
            .execute(pool)
            .await?;
    }
    Ok(())
}

#[cfg(not(feature = "postgres"))]
#[allow(dead_code)]
pub async fn run_postgres(_pool: &()) -> Result<()> {
    Ok(())
}

#[cfg(feature = "mysql")]
pub async fn run_mysql(pool: &sqlx::MySqlPool) -> Result<()> {
    sqlx::raw_sql(
        "CREATE TABLE IF NOT EXISTS _uchat_migrations (
            version INT PRIMARY KEY,
            name VARCHAR(255) NOT NULL,
            applied_at DATETIME NOT NULL DEFAULT CURRENT_TIMESTAMP
        )",
    )
    .execute(pool)
    .await
    .context("创建迁移记录表失败")?;

    for (version, name, sql) in MYSQL_MIGRATIONS {
        let applied: Option<i32> =
            sqlx::query_scalar("SELECT version FROM _uchat_migrations WHERE version = ?")
                .bind(*version)
                .fetch_optional(pool)
                .await?;
        if applied.is_some() {
            continue;
        }
        info!("应用数据库迁移 {}-{}", version, name);
        sqlx::raw_sql(sql)
            .execute(pool)
            .await
            .with_context(|| format!("执行 MySQL 迁移 {}-{} 失败", version, name))?;
        sqlx::query("INSERT INTO _uchat_migrations (version, name) VALUES (?, ?)")
            .bind(*version)
            .bind(*name)
            .execute(pool)
            .await?;
    }
    Ok(())
}

#[cfg(not(feature = "mysql"))]
#[allow(dead_code)]
pub async fn run_mysql(_pool: &()) -> Result<()> {
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn postgres_migrations_are_ordered() {
        let versions: Vec<i32> = POSTGRES_MIGRATIONS.iter().map(|m| m.0).collect();
        let mut sorted = versions.clone();
        sorted.sort_unstable();
        assert_eq!(versions, sorted);
        assert!(
            POSTGRES_MIGRATIONS
                .iter()
                .all(|(_, _, sql)| !sql.trim().is_empty())
        );
    }

    #[test]
    fn mysql_migrations_are_ordered() {
        let versions: Vec<i32> = MYSQL_MIGRATIONS.iter().map(|m| m.0).collect();
        let mut sorted = versions.clone();
        sorted.sort_unstable();
        assert_eq!(versions, sorted);
        assert!(
            MYSQL_MIGRATIONS
                .iter()
                .all(|(_, _, sql)| !sql.trim().is_empty())
        );
    }
}
