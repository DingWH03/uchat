use async_trait::async_trait;
use log::info;
mod local;
mod minio;

use std::sync::Arc;

#[derive(Debug, Clone)]
pub struct PresignedUpload {
    pub url: String,
    pub method: String,
    pub headers: Vec<(String, String)>,
}

#[derive(Debug, Clone)]
pub struct StorageObject {
    pub path: String,
    pub modified_epoch_secs: i64,
}

pub struct StorageConfig {
    pub endpoint: String,
    pub access_key: String,
    pub secret_key: String,
    pub bucket: String,
    pub base_url: String,
    pub local_dir: String,
}

pub enum StorageBackend {
    Minio,
    Local,
}

pub async fn init_storage(
    backend: StorageBackend,
    config: &StorageConfig,
) -> anyhow::Result<Arc<dyn ObjectStorage>> {
    match backend {
        StorageBackend::Minio => {
            let storage = minio::MinioStorage::new(
                &config.endpoint,
                &config.access_key,
                &config.secret_key,
                &config.bucket,
                &config.base_url,
            )
            .await?;
            storage.test_connection().await?;
            info!("MinIO storage initialized successfully");
            Ok(Arc::new(storage))
        }
        StorageBackend::Local => {
            let storage = local::LocalStorage::new(&config.local_dir, &config.base_url)?;
            info!("本地文件存储初始化成功: {}", config.local_dir);
            Ok(Arc::new(storage))
        }
    }
}

#[async_trait]
pub trait ObjectStorage: Send + Sync {
    /// 上传文件，返回公开 URL
    async fn upload(
        &self,
        object_path: &str,
        data: &bytes::Bytes,
        content_type: &str,
    ) -> anyhow::Result<String>;

    /// 删除文件
    async fn delete(&self, object_path: &str) -> anyhow::Result<()>;

    /// 获取公开 URL（可用于前端展示）
    fn get_url(&self, object_path: &str) -> String;

    /// 删除指定前缀下，除了指定保留文件之外的所有对象
    async fn delete_prefix_except(&self, prefix: &str, except_keys: &[&str]) -> anyhow::Result<()>;

    /// 读取对象内容（本地存储文件服务/下载使用）
    async fn read(&self, object_path: &str) -> anyhow::Result<Vec<u8>>;

    /// 列出指定前缀下对象（用于孤儿媒体清理；默认不支持时返回空）。
    async fn list_prefix(&self, _prefix: &str) -> anyhow::Result<Vec<StorageObject>> {
        Ok(Vec::new())
    }

    /// 生成客户端直传（PUT）预签名 URL；不支持直传的存储返回 None。
    async fn presigned_upload(
        &self,
        _object_path: &str,
        _content_type: &str,
        _expires_secs: u64,
    ) -> anyhow::Result<Option<PresignedUpload>> {
        Ok(None)
    }

    /// 判断对象是否存在（用于直传 commit 校验）。
    async fn object_exists(&self, object_path: &str) -> anyhow::Result<bool> {
        let _ = object_path;
        Ok(true)
    }
}
