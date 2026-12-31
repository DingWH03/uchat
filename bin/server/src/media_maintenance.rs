//! 孤儿媒体对象清理：定期对比数据库引用与非文本消息对象，删除超过宽限期的无引用对象（含缩略图）。
use std::collections::HashSet;
use std::sync::Arc;
use std::time::{Duration, SystemTime, UNIX_EPOCH};

use log::{info, warn};

use crate::db::DB;
use crate::media_thumbnail::{is_object_referenced, is_old_enough};
use crate::metrics::METRICS;
use crate::storage::{ObjectStorage, StorageObject};

const MEDIA_PREFIX: &str = "media/";
const MIN_AGE_SECS: i64 = 24 * 3600;
const CLEANUP_INTERVAL: Duration = Duration::from_secs(6 * 3600);
const INITIAL_DELAY: Duration = Duration::from_secs(10 * 60);

pub fn select_orphans<F>(
    objects: &[StorageObject],
    referenced_urls: &HashSet<String>,
    url_for: F,
    now_epoch_secs: i64,
    min_age_secs: i64,
) -> Vec<String>
where
    F: Fn(&str) -> String,
{
    objects
        .iter()
        .filter(|obj| obj.path.starts_with(MEDIA_PREFIX))
        .filter(|obj| is_old_enough(obj.modified_epoch_secs, now_epoch_secs, min_age_secs))
        .filter(|obj| {
            let url = url_for(&obj.path);
            !is_object_referenced(&obj.path, &url, referenced_urls)
        })
        .map(|obj| obj.path.clone())
        .collect()
}

pub async fn run_media_cleanup(
    db: &Arc<dyn DB>,
    storage: &Arc<dyn ObjectStorage>,
    now_epoch_secs: i64,
    min_age_secs: i64,
) -> anyhow::Result<usize> {
    let referenced = db
        .list_media_urls()
        .await
        .map_err(|e| anyhow::anyhow!("读取媒体引用失败: {e}"))?;
    let objects = storage.list_prefix(MEDIA_PREFIX).await?;
    let orphans = select_orphans(
        &objects,
        &referenced,
        |path| storage.get_url(path),
        now_epoch_secs,
        min_age_secs,
    );
    let mut deleted = 0usize;
    for path in orphans {
        match storage.delete(&path).await {
            Ok(()) => deleted += 1,
            Err(e) => warn!("删除孤儿媒体对象失败 {}: {}", path, e),
        }
    }
    if deleted > 0 {
        METRICS.media_cleanup_deleted(deleted);
        info!("孤儿媒体清理完成: deleted={}", deleted);
    }
    Ok(deleted)
}

pub fn spawn_media_cleanup(db: Arc<dyn DB>, storage: Arc<dyn ObjectStorage>) {
    tokio::spawn(async move {
        let mut interval = tokio::time::interval_at(
            tokio::time::Instant::now() + INITIAL_DELAY,
            CLEANUP_INTERVAL,
        );
        loop {
            interval.tick().await;
            let now = SystemTime::now()
                .duration_since(UNIX_EPOCH)
                .map(|d| d.as_secs() as i64)
                .unwrap_or(0);
            match run_media_cleanup(&db, &storage, now, MIN_AGE_SECS).await {
                Ok(count) => {
                    if count > 0 {
                        info!("媒体清理任务完成: deleted={}", count);
                    }
                }
                Err(e) => warn!("媒体清理任务失败: {}", e),
            }
        }
    });
}

#[cfg(test)]
mod tests {
    use super::*;

    fn obj(path: &str, modified: i64) -> StorageObject {
        StorageObject {
            path: path.to_string(),
            modified_epoch_secs: modified,
        }
    }

    #[test]
    fn selects_only_old_unreferenced_media() {
        let objects = vec![
            obj("media/1/a.png", 100),
            obj("media/1/a_thumb.jpg", 100),
            obj("media/1/orphan.png", 100),
            obj("media/1/new.png", 999_999),
            obj("avatars/1/a.png", 100),
        ];
        let mut refs = HashSet::new();
        refs.insert("http://cdn/media/1/a.png".to_string());
        let now = 100 + 86_400;
        let orphans = select_orphans(&objects, &refs, |p| format!("http://cdn/{p}"), now, 86_400);
        assert_eq!(orphans, vec!["media/1/orphan.png".to_string()]);
    }
}
