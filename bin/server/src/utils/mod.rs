pub mod build_info;
use bytes::Bytes;
use std::collections::hash_map::DefaultHasher;
use std::hash::{Hash, Hasher};

/// 返回不可逆的会话指纹用于日志关联，避免将原始 session 令牌写入日志。
pub fn session_fingerprint(session_id: &str) -> String {
    let mut hasher = DefaultHasher::new();
    session_id.hash(&mut hasher);
    format!("{:016x}", hasher.finish())
}


/// 检查魔数，返回识别出的 MIME 类型
pub fn detect_image_type(bytes: &Bytes) -> Option<&'static str> {
    let slice = bytes.as_ref();

    if slice.len() >= 8 && slice.starts_with(&[0x89, b'P', b'N', b'G', 0x0D, 0x0A, 0x1A, 0x0A]) {
        return Some("image/png");
    }

    if slice.len() >= 3 && slice.starts_with(&[0xFF, 0xD8, 0xFF]) {
        return Some("image/jpeg");
    }

    if slice.len() >= 12 && &slice[..4] == b"RIFF" && &slice[8..12] == b"WEBP" {
        return Some("image/webp");
    }

    None
}