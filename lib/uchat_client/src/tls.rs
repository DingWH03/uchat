//! 跨平台客户端 TLS 信任配置。
//!
//! 根证书来源：
//! - 内置 Mozilla 根证书（`webpki-roots`）：Android/桌面通用，修复 Android 上
//!   `rustls-native-certs` 无法读取系统 CA 导致 HTTPS/WSS 全部失败的问题；
//! - 系统证书（`rustls-native-certs` 以及 Android 系统 CA 目录）；
//! - 私有 CA：`UCHAT_CA_CERT_FILE` / `UCHAT_CA_CERT_DIR` / `SSL_CERT_FILE` /
//!   `SSL_CERT_DIR`，以及应用数据目录下的 `ca_cert.pem` / `ca_cert/`。

use std::env;
use std::fs;
use std::path::{Path, PathBuf};
use std::sync::Arc;

use anyhow::{Context, Result};
use rustls::pki_types::CertificateDer;
use rustls::pki_types::pem::PemObject;
use rustls::{ClientConfig, RootCertStore};

fn push_env_path(paths: &mut Vec<PathBuf>, key: &str) {
    if let Ok(value) = env::var(key) {
        let trimmed = value.trim();
        if !trimmed.is_empty() {
            paths.push(PathBuf::from(trimmed));
        }
    }
}

/// 返回客户端需要额外加载的私有 CA 文件/目录列表。
pub fn default_extra_ca_paths(data_dir: Option<&Path>) -> Vec<PathBuf> {
    let mut paths = Vec::new();
    push_env_path(&mut paths, "UCHAT_CA_CERT_FILE");
    push_env_path(&mut paths, "UCHAT_CA_CERT_DIR");
    push_env_path(&mut paths, "SSL_CERT_FILE");
    push_env_path(&mut paths, "SSL_CERT_DIR");
    if let Some(dir) = data_dir {
        paths.push(dir.join("ca_cert.pem"));
        paths.push(dir.join("ca_cert.crt"));
        paths.push(dir.join("ca_certs.pem"));
        paths.push(dir.join("ca_cert"));
    }
    paths
}

fn add_pem_or_der(bytes: &[u8], roots: &mut RootCertStore) -> usize {
    if bytes.is_empty() {
        return 0;
    }
    let mut added = 0;
    let mut saw_pem = false;
    for cert in CertificateDer::pem_slice_iter(bytes) {
        saw_pem = true;
        if let Ok(cert) = cert
            && roots.add(cert).is_ok()
        {
            added += 1;
        }
    }
    if !saw_pem && roots.add(CertificateDer::from(bytes.to_vec())).is_ok() {
        added = 1;
    }
    added
}

fn load_ca_path(path: &Path, roots: &mut RootCertStore) -> usize {
    let Ok(metadata) = fs::metadata(path) else {
        return 0;
    };
    if metadata.is_dir() {
        let mut added = 0;
        if let Ok(entries) = fs::read_dir(path) {
            for entry in entries.flatten() {
                let candidate = entry.path();
                if candidate.is_file()
                    && let Ok(bytes) = fs::read(&candidate)
                {
                    added += add_pem_or_der(&bytes, roots);
                }
            }
        }
        added
    } else {
        fs::read(path)
            .map(|bytes| add_pem_or_der(&bytes, roots))
            .unwrap_or(0)
    }
}

pub(crate) fn load_root_store(extra_ca: &[PathBuf]) -> RootCertStore {
    let mut roots = RootCertStore::empty();
    roots.extend(webpki_roots::TLS_SERVER_ROOTS.iter().cloned());

    let native = rustls_native_certs::load_native_certs();
    for cert in native.certs {
        let _ = roots.add(cert);
    }

    #[cfg(target_os = "android")]
    {
        // Android 系统证书为 PEM 文件（按 subject hash 命名），不同版本路径不同；
        // 用户安装的 CA 目录可能受 SELinux 限制，读取失败时静默跳过。
        for dir in [
            "/apex/com.android.conscrypt/cacerts",
            "/apex/com.android.runtime/etc/security/cacerts",
            "/system/etc/security/cacerts",
            "/data/misc/user/0/cacerts-added",
        ] {
            let _ = load_ca_path(Path::new(dir), &mut roots);
        }
    }

    for path in extra_ca {
        let _ = load_ca_path(path, &mut roots);
    }
    roots
}

/// 构建包含 webpki 根证书、系统证书与私有 CA 的 rustls 客户端配置。
pub fn build_client_config(extra_ca: &[PathBuf], alpn: &[&[u8]]) -> Result<ClientConfig> {
    let roots = load_root_store(extra_ca);

    let provider = Arc::new(rustls::crypto::ring::default_provider());
    let mut config = ClientConfig::builder_with_provider(provider)
        .with_safe_default_protocol_versions()
        .context("初始化 TLS 协议版本失败")?
        .with_root_certificates(roots)
        .with_no_client_auth();
    config.alpn_protocols = alpn.iter().map(|proto| proto.to_vec()).collect();
    Ok(config)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn loads_private_ca_pem_and_builds_config() {
        let dir = std::env::temp_dir().join(format!("uchat-tls-test-{}", std::process::id()));
        let _ = fs::remove_dir_all(&dir);
        fs::create_dir_all(&dir).unwrap();
        let ca_path = dir.join("ca_cert.pem");
        // 使用一个占位证书块验证 PEM 解析不会 panic；真实证书校验由集成测试覆盖。
        let cert = rcgen_placeholder_cert();
        fs::write(&ca_path, cert).unwrap();
        assert!(!load_root_store(&[]).is_empty(), "内置 webpki 根证书应存在");
        let config = build_client_config(&[ca_path], &[b"http/1.1"]).unwrap();
        assert_eq!(config.alpn_protocols, vec![b"http/1.1".to_vec()]);
        let _ = fs::remove_dir_all(&dir);
    }

    fn rcgen_placeholder_cert() -> &'static str {
        // 仅用于解析测试的自签占位 PEM（Launchpad/自签证书格式）。
        "-----BEGIN CERTIFICATE-----\nMIIBkTCB+wIJAK0B\n-----END CERTIFICATE-----\n"
    }
}
