use std::fs;
#[cfg(unix)]
use std::fs::OpenOptions;
#[cfg(unix)]
use std::io::Write;
use std::path::{Path, PathBuf};

use aes_gcm::aead::{Aead, KeyInit};
use aes_gcm::{Aes256Gcm, Nonce};
use anyhow::{Context, anyhow};
use rand::RngCore;
use rand::rngs::OsRng;

/// 加密的本地会话存储：令牌使用随机 256-bit 设备密钥 + AES-256-GCM 加密，
/// 密文写入权限 0600 的文件，不再把明文 session 保存到 SQLite。
pub struct SecureSessionStore {
    data_dir: PathBuf,
    key_path: PathBuf,
    session_path: PathBuf,
}

impl SecureSessionStore {
    pub fn new(data_dir: &Path) -> Self {
        Self {
            data_dir: data_dir.to_path_buf(),
            key_path: data_dir.join(".device_key"),
            session_path: data_dir.join("session.enc"),
        }
    }

    fn load_or_create_key(&self) -> anyhow::Result<[u8; 32]> {
        if self.key_path.exists() {
            let bytes = fs::read(&self.key_path).context("读取设备密钥失败")?;
            if bytes.len() != 32 {
                return Err(anyhow!("设备密钥长度非法"));
            }
            let mut key = [0u8; 32];
            key.copy_from_slice(&bytes);
            return Ok(key);
        }
        let mut key = [0u8; 32];
        OsRng.fill_bytes(&mut key);
        write_private_file(&self.key_path, &key)?;
        Ok(key)
    }

    pub fn save(&self, user_id: u32, session_id: &str) -> anyhow::Result<()> {
        let key = self.load_or_create_key()?;
        let cipher = Aes256Gcm::new_from_slice(&key).map_err(|_| anyhow!("初始化加密器失败"))?;
        let mut nonce_bytes = [0u8; 12];
        OsRng.fill_bytes(&mut nonce_bytes);
        let nonce = Nonce::from(nonce_bytes);
        let plaintext = serde_json::to_vec(&serde_json::json!({
            "user_id": user_id,
            "session_id": session_id,
        }))?;
        let ciphertext = cipher
            .encrypt(&nonce, plaintext.as_slice())
            .map_err(|_| anyhow!("会话加密失败"))?;
        let mut blob = Vec::with_capacity(12 + ciphertext.len());
        blob.extend_from_slice(&nonce_bytes);
        blob.extend_from_slice(&ciphertext);
        let encoded = hex_encode(&blob);
        write_private_file(&self.session_path, encoded.as_bytes())?;
        Ok(())
    }

    pub fn load(&self) -> anyhow::Result<Option<(u32, String)>> {
        if !self.session_path.exists() {
            return Ok(None);
        }
        let key = self.load_or_create_key()?;
        let encoded = fs::read_to_string(&self.session_path).context("读取加密会话失败")?;
        let blob = hex_decode(encoded.trim()).ok_or_else(|| anyhow!("会话密文格式非法"))?;
        if blob.len() <= 12 {
            return Err(anyhow!("会话密文长度非法"));
        }
        let (nonce_bytes, ciphertext) = blob.split_at(12);
        let cipher = Aes256Gcm::new_from_slice(&key).map_err(|_| anyhow!("初始化加密器失败"))?;
        let nonce = Nonce::try_from(nonce_bytes).map_err(|_| anyhow!("初始化 nonce 失败"))?;
        let plaintext = cipher
            .decrypt(&nonce, ciphertext)
            .map_err(|_| anyhow!("会话解密失败（密钥不匹配或数据被篡改）"))?;
        let value: serde_json::Value = serde_json::from_slice(&plaintext)?;
        let user_id = value
            .get("user_id")
            .and_then(|v| v.as_u64())
            .ok_or_else(|| anyhow!("会话数据缺少 user_id"))? as u32;
        let session_id = value
            .get("session_id")
            .and_then(|v| v.as_str())
            .ok_or_else(|| anyhow!("会话数据缺少 session_id"))?
            .to_string();
        Ok(Some((user_id, session_id)))
    }

    pub fn clear(&self) -> anyhow::Result<()> {
        if self.session_path.exists() {
            fs::remove_file(&self.session_path)?;
        }
        Ok(())
    }

    pub fn data_dir(&self) -> &Path {
        &self.data_dir
    }
}

fn write_private_file(path: &Path, bytes: &[u8]) -> anyhow::Result<()> {
    let tmp = path.with_extension(format!("tmp{}", std::process::id()));
    #[cfg(unix)]
    {
        use std::os::unix::fs::OpenOptionsExt;
        let mut file = OpenOptions::new()
            .create(true)
            .truncate(true)
            .write(true)
            .mode(0o600)
            .open(&tmp)?;
        file.write_all(bytes)?;
        file.sync_all()?;
    }
    #[cfg(not(unix))]
    {
        fs::write(&tmp, bytes)?;
    }
    fs::rename(&tmp, path)?;
    #[cfg(unix)]
    {
        use std::os::unix::fs::PermissionsExt;
        let mut perms = fs::metadata(path)?.permissions();
        perms.set_mode(0o600);
        fs::set_permissions(path, perms)?;
    }
    Ok(())
}

fn hex_encode(bytes: &[u8]) -> String {
    const HEX: &[u8; 16] = b"0123456789abcdef";
    let mut out = String::with_capacity(bytes.len() * 2);
    for &b in bytes {
        out.push(HEX[(b >> 4) as usize] as char);
        out.push(HEX[(b & 0x0f) as usize] as char);
    }
    out
}

fn hex_decode(input: &str) -> Option<Vec<u8>> {
    if !input.len().is_multiple_of(2) {
        return None;
    }
    let (pairs, _) = input.as_bytes().as_chunks::<2>();
    let mut out = Vec::with_capacity(pairs.len());
    for pair in pairs {
        let hi = hex_val(pair[0])?;
        let lo = hex_val(pair[1])?;
        out.push((hi << 4) | lo);
    }
    Some(out)
}

fn hex_val(c: u8) -> Option<u8> {
    match c {
        b'0'..=b'9' => Some(c - b'0'),
        b'a'..=b'f' => Some(c - b'a' + 10),
        b'A'..=b'F' => Some(c - b'A' + 10),
        _ => None,
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::time::{SystemTime, UNIX_EPOCH};

    fn temp_dir() -> PathBuf {
        let nanos = SystemTime::now()
            .duration_since(UNIX_EPOCH)
            .unwrap()
            .as_nanos();
        let dir = std::env::temp_dir().join(format!("uchat-secure-{}-{nanos}", std::process::id()));
        fs::create_dir_all(&dir).unwrap();
        dir
    }

    #[test]
    fn encrypts_session_and_rejects_plaintext_or_tampering() {
        let dir = temp_dir();
        let store = SecureSessionStore::new(&dir);
        store.save(42, "super-secret-session-token").unwrap();
        let raw = fs::read_to_string(dir.join("session.enc")).unwrap();
        assert!(!raw.contains("super-secret-session-token"));
        assert_eq!(
            store.load().unwrap(),
            Some((42, "super-secret-session-token".to_string()))
        );
        // 篡改密文应解密失败
        let mut bytes = raw.into_bytes();
        bytes[4] = if bytes[4] == b'0' { b'1' } else { b'0' };
        fs::write(dir.join("session.enc"), &bytes).unwrap();
        assert!(store.load().is_err());
        store.clear().unwrap();
        assert!(store.load().unwrap().is_none());
        let _ = fs::remove_dir_all(dir);
    }
}
