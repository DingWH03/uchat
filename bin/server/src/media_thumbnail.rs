//! 媒体缩略图生成：图片使用 `image` crate 缩放并编码 JPEG；视频/其他图片格式尝试调用系统 ffmpeg。
//! 缩略图遵循对象路径约定：`media/.../uuid.ext` -> `media/.../uuid_thumb.jpg`，客户端据此推导 URL，
//! 生成失败不影响原媒体上传与发送。
use std::io::Cursor;
use std::time::Duration;

use bytes::Bytes;
use log::warn;
use tokio::process::Command;
use uchat_model::MessageType;

pub fn thumbnail_object_path(object_path: &str) -> String {
    let slash = object_path.rfind('/').map(|i| i as isize).unwrap_or(-1);
    let dot = object_path.rfind('.').map(|i| i as isize).unwrap_or(-1);
    if dot > slash && dot >= 0 {
        format!("{}_thumb.jpg", &object_path[..dot as usize])
    } else {
        format!("{object_path}_thumb.jpg")
    }
}

pub fn render_image_thumbnail(bytes: &[u8], max_size: u32) -> Option<Vec<u8>> {
    let reader = image::ImageReader::new(Cursor::new(bytes))
        .with_guessed_format()
        .ok()?;
    let (width, height) = reader.into_dimensions().ok()?;
    // 防止解压炸弹：拒绝异常巨大的图片尺寸。
    if width == 0 || height == 0 || width > 8000 || height > 8000 {
        return None;
    }
    let image = image::load_from_memory(bytes).ok()?;
    let thumb = image.thumbnail(max_size, max_size);
    let rgb = thumb.to_rgb8();
    let mut out = Vec::new();
    let mut encoder = image::codecs::jpeg::JpegEncoder::new_with_quality(&mut out, 75);
    encoder.encode_image(&rgb).ok()?;
    Some(out)
}

async fn ffmpeg_thumbnail(bytes: Bytes) -> Option<Bytes> {
    let id = uuid::Uuid::new_v4();
    let dir = std::env::temp_dir();
    let input = dir.join(format!("uchat-thumb-{id}.input"));
    let output = dir.join(format!("uchat-thumb-{id}.jpg"));
    if let Err(e) = tokio::fs::write(&input, &bytes).await {
        warn!("写入缩略图临时文件失败: {e}");
        return None;
    }
    let result = tokio::time::timeout(
        Duration::from_secs(12),
        Command::new("ffmpeg")
            .arg("-y")
            .arg("-loglevel")
            .arg("error")
            .arg("-i")
            .arg(&input)
            .arg("-frames:v")
            .arg("1")
            .arg("-vf")
            .arg("scale='min(320,iw)':-2")
            .arg("-q:v")
            .arg("5")
            .arg(&output)
            .status(),
    )
    .await;
    let thumb = match result {
        Ok(Ok(status)) if status.success() => tokio::fs::read(&output).await.ok().map(Bytes::from),
        Ok(Ok(status)) => {
            warn!("ffmpeg 生成缩略图失败: status={status}");
            None
        }
        Ok(Err(e)) => {
            log::debug!("ffmpeg 不可用或启动失败: {e}");
            None
        }
        Err(_) => {
            warn!("ffmpeg 生成缩略图超时");
            None
        }
    };
    let _ = tokio::fs::remove_file(&input).await;
    let _ = tokio::fs::remove_file(&output).await;
    thumb
}

/// 尽力生成缩略图 JPEG 字节；不支持的类型或工具缺失时返回 None。
pub async fn generate_media_thumbnail(bytes: Bytes, message_type: MessageType) -> Option<Bytes> {
    if message_type == MessageType::Image {
        let bytes_for_blocking = bytes.clone();
        if let Ok(Some(data)) =
            tokio::task::spawn_blocking(move || render_image_thumbnail(&bytes_for_blocking, 320))
                .await
        {
            return Some(Bytes::from(data));
        }
    }
    if matches!(message_type, MessageType::Image | MessageType::Video) {
        return ffmpeg_thumbnail(bytes).await;
    }
    None
}

/// 判断缩略图/对象是否被消息引用（用于孤儿对象清理）。
pub fn is_object_referenced(
    path: &str,
    object_url: &str,
    referenced_urls: &std::collections::HashSet<String>,
) -> bool {
    if referenced_urls.contains(object_url) {
        return true;
    }
    if let Some(base) = path.strip_suffix("_thumb.jpg") {
        let needle = format!("/{base}.");
        return referenced_urls
            .iter()
            .any(|url| url.contains(&needle) || url.starts_with(&format!("{base}.")));
    }
    false
}

pub fn is_old_enough(modified_epoch_secs: i64, now_epoch_secs: i64, min_age_secs: i64) -> bool {
    now_epoch_secs.saturating_sub(modified_epoch_secs) >= min_age_secs
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn thumbnail_path_replaces_extension() {
        assert_eq!(
            thumbnail_object_path("media/1/uuid.png"),
            "media/1/uuid_thumb.jpg"
        );
        assert_eq!(
            thumbnail_object_path("media/1/uuid"),
            "media/1/uuid_thumb.jpg"
        );
    }

    #[test]
    fn renders_png_thumbnail_as_jpeg() {
        let mut img = image::RgbaImage::from_pixel(640, 480, image::Rgba([10, 120, 220, 255]));
        img.put_pixel(0, 0, image::Rgba([255, 0, 0, 255]));
        let mut png = Vec::new();
        image::DynamicImage::ImageRgba8(img)
            .write_to(&mut Cursor::new(&mut png), image::ImageFormat::Png)
            .unwrap();
        let thumb = render_image_thumbnail(&png, 320).expect("thumbnail");
        assert!(thumb.len() > 100);
        assert_eq!(&thumb[..2], &[0xff, 0xd8]);
        let decoded = image::load_from_memory(&thumb).unwrap();
        assert!(decoded.width() <= 320 && decoded.height() <= 320);
    }

    #[test]
    fn rejects_oversized_dimensions_header() {
        let mut png = Vec::new();
        // 仅伪造 PNG 签名 + 过长尺寸无法解码，应安全返回 None。
        png.extend_from_slice(&[0x89, b'P', b'N', b'G', 0x0d, 0x0a, 0x1a, 0x0a]);
        assert!(render_image_thumbnail(&png, 320).is_none());
    }

    #[test]
    fn references_cover_original_and_thumbnail() {
        let mut refs = std::collections::HashSet::new();
        refs.insert("http://s3/uchat/media/1/a.png".to_string());
        assert!(is_object_referenced(
            "media/1/a.png",
            "http://s3/uchat/media/1/a.png",
            &refs
        ));
        assert!(is_object_referenced(
            "media/1/a_thumb.jpg",
            "http://s3/uchat/media/1/a_thumb.jpg",
            &refs
        ));
        assert!(!is_object_referenced(
            "media/1/other_thumb.jpg",
            "http://s3/uchat/media/1/other_thumb.jpg",
            &refs
        ));
    }

    #[test]
    fn age_check() {
        assert!(is_old_enough(100, 100 + 86400, 86400));
        assert!(!is_old_enough(100, 100 + 86399, 86400));
    }
}
