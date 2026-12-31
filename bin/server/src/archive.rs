//! 消息保留策略：按天将超过保留期的消息批量迁移到归档表。
use std::sync::Arc;
use std::time::{Duration, SystemTime, UNIX_EPOCH};

use log::{info, warn};

use crate::db::DB;
use crate::metrics::METRICS;

const ARCHIVE_BATCH_SIZE: u32 = 500;

fn now_ms() -> i64 {
    SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .map(|d| d.as_millis() as i64)
        .unwrap_or(0)
}

pub async fn run_archive_once(
    db: &Arc<dyn DB>,
    cutoff_ms: i64,
    max_batches: usize,
) -> anyhow::Result<(u64, u64)> {
    let mut total_private = 0u64;
    let mut total_group = 0u64;
    for _ in 0..max_batches.max(1) {
        let (private, group) = db
            .archive_messages_before(cutoff_ms, ARCHIVE_BATCH_SIZE)
            .await
            .map_err(|e| anyhow::anyhow!("归档消息失败: {e}"))?;
        total_private += private;
        total_group += group;
        if private == 0 && group == 0 {
            break;
        }
    }
    METRICS.messages_archived(total_private + total_group);
    Ok((total_private, total_group))
}

pub fn spawn_archive_task(db: Arc<dyn DB>, retention_days: u64) {
    if retention_days == 0 {
        return;
    }
    tokio::spawn(async move {
        let mut interval = tokio::time::interval_at(
            tokio::time::Instant::now() + Duration::from_secs(300),
            Duration::from_secs(24 * 3600),
        );
        loop {
            interval.tick().await;
            let cutoff = now_ms() - (retention_days as i64) * 86_400_000;
            match run_archive_once(&db, cutoff, 200).await {
                Ok((private, group)) if private + group > 0 => {
                    info!("消息归档完成: private={} group={}", private, group);
                }
                Ok(_) => {}
                Err(e) => warn!("消息归档任务失败: {}", e),
            }
        }
    });
}
