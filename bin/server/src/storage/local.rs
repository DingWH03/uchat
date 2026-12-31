use std::path::{Path, PathBuf};

use anyhow::{Context, Result, bail};
use async_trait::async_trait;

use super::ObjectStorage;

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
}

#[cfg(test)]
mod tests {
    use super::*;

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
