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
    (
        4,
        "message_changes",
        include_str!("../../migrations/postgres/0004_message_changes.sql"),
    ),
    (
        5,
        "push",
        include_str!("../../migrations/postgres/0005_push.sql"),
    ),
    (
        6,
        "push_provider",
        include_str!("../../migrations/postgres/0006_push_provider.sql"),
    ),
    (
        7,
        "next_iteration",
        include_str!("../../migrations/postgres/0007_next_iteration.sql"),
    ),
    (
        8,
        "dead_letters",
        include_str!("../../migrations/postgres/0008_dead_letters.sql"),
    ),
    (
        9,
        "interactions_preferences",
        include_str!("../../migrations/postgres/0009_interactions_preferences.sql"),
    ),
    (
        10,
        "search_archive",
        include_str!("../../migrations/postgres/0010_search_archive.sql"),
    ),
    (
        11,
        "notification_preferences",
        include_str!("../../migrations/postgres/0011_notification_preferences.sql"),
    ),
    (
        12,
        "audit_logs",
        include_str!("../../migrations/postgres/0012_audit_logs.sql"),
    ),
    (
        13,
        "friend_request_history",
        include_str!("../../migrations/postgres/0013_friend_request_history.sql"),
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
    (
        4,
        "message_changes",
        include_str!("../../migrations/mysql/0004_message_changes.sql"),
    ),
    (
        5,
        "push",
        include_str!("../../migrations/mysql/0005_push.sql"),
    ),
    (
        6,
        "drop_triggers",
        include_str!("../../migrations/mysql/0006_drop_triggers.sql"),
    ),
    (
        7,
        "push_provider",
        include_str!("../../migrations/mysql/0007_push_provider.sql"),
    ),
];

/// 当前二进制支持的最新数据库 schema 版本。
pub fn latest_version() -> u32 {
    #[cfg(feature = "postgres")]
    {
        return POSTGRES_MIGRATIONS
            .last()
            .map(|(version, _, _)| *version as u32)
            .unwrap_or(0);
    }
    #[cfg(all(not(feature = "postgres"), feature = "mysql"))]
    {
        return MYSQL_MIGRATIONS
            .last()
            .map(|(version, _, _)| *version as u32)
            .unwrap_or(0);
    }
    #[allow(unreachable_code)]
    0
}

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
        for statement in split_mysql_statements(sql) {
            if statement.trim().is_empty() {
                continue;
            }
            sqlx::raw_sql(statement.as_str())
                .execute(pool)
                .await
                .with_context(|| {
                    format!(
                        "执行 MySQL 迁移 {}-{} 失败: {}",
                        version,
                        name,
                        statement.chars().take(120).collect::<String>()
                    )
                })?;
        }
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

/// MySQL 触发器体内含分号，服务端 SQL 协议不支持 DELIMITER，因此在 Rust 侧拆分语句。
#[cfg_attr(not(feature = "mysql"), allow(dead_code))]
fn split_mysql_statements(sql: &str) -> Vec<String> {
    let mut statements = Vec::new();
    let mut current = String::new();
    let mut quote: Option<char> = None;
    let mut chars = sql.chars().peekable();
    while let Some(ch) = chars.next() {
        if let Some(q) = quote {
            current.push(ch);
            if ch == '\\' {
                if let Some(next) = chars.next() {
                    current.push(next);
                }
            } else if ch == q {
                quote = None;
            }
            continue;
        }
        if ch == '\'' || ch == '"' || ch == '`' {
            quote = Some(ch);
            current.push(ch);
            continue;
        }
        if ch == '-' && chars.peek() == Some(&'-') {
            // 行注释
            current.push(ch);
            for next in chars.by_ref() {
                current.push(next);
                if next == '\n' {
                    break;
                }
            }
            continue;
        }
        if ch == ';' {
            let trimmed_upper = current.trim().to_ascii_uppercase();
            let is_trigger = trimmed_upper.starts_with("CREATE TRIGGER");
            let ends_with_end = trimmed_upper
                .split_whitespace()
                .last()
                .is_some_and(|word| word == "END");
            if is_trigger && !ends_with_end {
                current.push(ch);
                continue;
            }
            current.push(ch);
            statements.push(current.trim().to_string());
            current.clear();
            continue;
        }
        current.push(ch);
    }
    if !current.trim().is_empty() {
        statements.push(current.trim().to_string());
    }
    statements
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
    fn mysql_splitter_keeps_trigger_bodies_together() {
        let sql = "CREATE TABLE a (id INT);\nCREATE TRIGGER trg AFTER INSERT ON a FOR EACH ROW BEGIN\n UPDATE a SET id = 1;\nEND;\nINSERT INTO a VALUES (1);";
        let statements = split_mysql_statements(sql);
        assert_eq!(statements.len(), 3);
        assert!(statements[1].starts_with("CREATE TRIGGER"));
        assert!(statements[1].contains("UPDATE a SET id = 1;"));
        assert!(statements[2].starts_with("INSERT INTO"));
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
