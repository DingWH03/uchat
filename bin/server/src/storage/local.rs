use std::path::{Path, PathBuf};
use std::time::UNIX_EPOCH;

use anyhow::{Context, Result, bail};
use async_trait::async_trait;

use super::{ObjectStorage, StorageObject};

#[derive(Clone)]
pub struct LocalStorage {
    root: PathBuf,
    base_url: String,
}

impl LocalStorage {
    pub fn new(root: &str, base_url: &str) -> Result<Self> {
        let root = PathBuf::from(root);
        std::fs::create_dir_all(&root)
            .with_context(|| format!("创建本地存储目录失败: {}", root.display()))?;
        Ok(Self {
            root,
            base_url: base_url.trim_end_matches('/').to_string(),
        })
    }

    fn safe_path(&self, object_path: &str) -> Result<PathBuf> {
        let rel = Path::new(object_path);
        if rel.is_absolute()
            || rel.components().any(|c| {
                matches!(
                    c,
                    std::path::Component::ParentDir
                        | std::path::Component::RootDir
                        | std::path::Component::Prefix(_)
                )
            })
        {
            bail!("非法对象路径");
        }
        Ok(self.root.join(rel))
    }
}

#[async_trait]
impl ObjectStorage for LocalStorage {
    async fn upload(
        &self,
        object_path: &str,
        data: &bytes::Bytes,
        _content_type: &str,
    ) -> Result<String> {
        let path = self.safe_path(object_path)?;
        if let Some(parent) = path.parent() {
            tokio::fs::create_dir_all(parent).await?;
        }
        let data = data.clone();
        tokio::task::spawn_blocking(move || -> Result<()> {
            let tmp = path.with_extension(format!(
                "{}.tmp",
                path.extension().and_then(|e| e.to_str()).unwrap_or("bin")
            ));
            std::fs::write(&tmp, data.as_ref())?;
            std::fs::rename(&tmp, &path)?;
            Ok(())
        })
        .await??;
        Ok(self.get_url(object_path))
    }

    async fn delete(&self, object_path: &str) -> Result<()> {
        let path = self.safe_path(object_path)?;
        match tokio::fs::remove_file(path).await {
            Ok(()) => Ok(()),
            Err(e) if e.kind() == std::io::ErrorKind::NotFound => Ok(()),
            Err(e) => Err(e.into()),
        }
    }

    fn get_url(&self, object_path: &str) -> String {
        format!("{}/{}", self.base_url, object_path.trim_start_matches('/'))
    }

    async fn delete_prefix_except(&self, prefix: &str, except_keys: &[&str]) -> Result<()> {
        let prefix_owned = prefix.to_string();
        let prefix_dir = self.safe_path(prefix_owned.trim_end_matches('/'))?;
        let keys: Vec<String> = except_keys.iter().map(|k| k.to_string()).collect();
        tokio::task::spawn_blocking(move || -> Result<()> {
            if !prefix_dir.exists() {
                return Ok(());
            }
            for entry in std::fs::read_dir(&prefix_dir)? {
                let entry = entry?;
                let path = entry.path();
                if path.is_file() {
                    let rel = path
                        .strip_prefix(&prefix_dir)
                        .unwrap_or(&path)
                        .to_string_lossy();
                    let full_key = format!("{}/{}", prefix_owned.trim_end_matches('/'), rel);
                    if !keys.iter().any(|k| k == &full_key || k == rel.as_ref()) {
                        std::fs::remove_file(&path)?;
                    }
                }
            }
            Ok(())
        })
        .await??;
        Ok(())
    }

    async fn read(&self, object_path: &str) -> Result<Vec<u8>> {
        let path = self.safe_path(object_path)?;
        Ok(tokio::fs::read(path).await?)
    }

    async fn object_exists(&self, object_path: &str) -> Result<bool> {
        let path = self.safe_path(object_path)?;
        Ok(tokio::fs::metadata(path).await.is_ok())
    }

    async fn list_prefix(&self, prefix: &str) -> Result<Vec<StorageObject>> {
        let root = self.root.clone();
        let prefix_owned = prefix.trim_matches('/').to_string();
        tokio::task::spawn_blocking(move || -> Result<Vec<StorageObject>> {
            let base = if prefix_owned.is_empty() {
                root.clone()
            } else {
                root.join(&prefix_owned)
            };
            if !base.exists() {
                return Ok(Vec::new());
            }
            let mut stack = vec![base];
            let mut objects = Vec::new();
            while let Some(dir) = stack.pop() {
                for entry in std::fs::read_dir(&dir)? {
                    let entry = entry?;
                    let path = entry.path();
                    let meta = entry.metadata()?;
                    if meta.is_dir() {
                        stack.push(path);
                    } else if meta.is_file() {
                        let rel = path
                            .strip_prefix(&root)
                            .unwrap_or(&path)
                            .to_string_lossy()
                            .replace('\\', "/");
                        let modified = meta
                            .modified()
                            .ok()
                            .and_then(|t| t.duration_since(UNIX_EPOCH).ok())
                            .map(|d| d.as_secs() as i64)
                            .unwrap_or(0);
                        objects.push(StorageObject {
                            path: rel,
                            modified_epoch_secs: modified,
                        });
                    }
                }
            }
            Ok(objects)
        })
        .await?
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[tokio::test]
    async fn lists_objects_under_prefix() {
        let dir = std::env::temp_dir().join(format!("uchat-local-list-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        let storage =
            LocalStorage::new(dir.to_string_lossy().as_ref(), "http://localhost/files").unwrap();
        storage
            .upload(
                "media/1/a.png",
                &bytes::Bytes::from_static(b"abc"),
                "image/png",
            )
            .await
            .unwrap();
        storage
            .upload(
                "avatars/1/a.png",
                &bytes::Bytes::from_static(b"def"),
                "image/png",
            )
            .await
            .unwrap();
        let objects = storage.list_prefix("media/").await.unwrap();
        assert_eq!(objects.len(), 1);
        assert_eq!(objects[0].path, "media/1/a.png");
        assert!(objects[0].modified_epoch_secs > 0);
        let _ = std::fs::remove_dir_all(dir);
    }

    #[test]
    fn rejects_path_traversal() {
        let dir = std::env::temp_dir().join(format!("uchat-local-test-{}", std::process::id()));
        let storage =
            LocalStorage::new(dir.to_string_lossy().as_ref(), "http://localhost/files").unwrap();
        assert!(storage.safe_path("../secret").is_err());
        assert!(storage.safe_path("/etc/passwd").is_err());
        assert!(storage.safe_path("media/1/a.png").is_ok());
        let _ = std::fs::remove_dir_all(dir);
    }
}
