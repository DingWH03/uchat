use std::net::IpAddr;
use std::time::Duration;

use anyhow::{Context, anyhow, bail};
use url::{Host, Url};

pub const MAX_AVATAR_BYTES: usize = 2 * 1024 * 1024;
const AVATAR_TIMEOUT: Duration = Duration::from_secs(10);

/// 校验头像 URL：仅允许 http/https，禁止内嵌凭据，禁止在公网 API 下访问内网/回环地址。
pub fn validate_avatar_url(url_str: &str, api_base: &str) -> anyhow::Result<Url> {
    let url = Url::parse(url_str).with_context(|| "invalid avatar url")?;
    match url.scheme() {
        "http" | "https" => {}
        other => bail!("unsupported avatar url scheme: {other}"),
    }
    if !url.username().is_empty() || url.password().is_some() {
        bail!("avatar url must not contain credentials");
    }
    let host = url
        .host()
        .ok_or_else(|| anyhow!("avatar url missing host"))?;
    let api_url = Url::parse(api_base).ok();
    if let Some(api_host) = api_url.as_ref().and_then(|u| u.host())
        && host == api_host
    {
        return Ok(url);
    }
    if is_internal_host(&host) {
        bail!("avatar url points to an internal host");
    }
    Ok(url)
}

fn is_internal_host(host: &Host<&str>) -> bool {
    match host {
        Host::Ipv4(ip) => is_internal_ip(IpAddr::V4(*ip)),
        Host::Ipv6(ip) => is_internal_ip(IpAddr::V6(*ip)),
        Host::Domain(domain) => {
            let lower = domain.to_ascii_lowercase();
            lower == "localhost"
                || lower.ends_with(".localhost")
                || lower.ends_with(".local")
                || lower.ends_with(".internal")
        }
    }
}

fn is_internal_ip(ip: IpAddr) -> bool {
    match ip {
        IpAddr::V4(v4) => {
            v4.is_private()
                || v4.is_loopback()
                || v4.is_link_local()
                || v4.is_unspecified()
                || v4.is_broadcast()
                || v4.is_multicast()
        }
        IpAddr::V6(v6) => {
            let seg = v6.segments();
            let mapped_v4 = IpAddr::V4(std::net::Ipv4Addr::new(
                (seg[6] >> 8) as u8,
                seg[6] as u8,
                (seg[7] >> 8) as u8,
                seg[7] as u8,
            ));
            v6.is_loopback()
                || v6.is_unspecified()
                || v6.is_multicast()
                // fc00::/7 unique local
                || (seg[0] & 0xfe00) == 0xfc00
                // fe80::/10 link local
                || (seg[0] & 0xffc0) == 0xfe80
                // ::ffff:0:0/96 IPv4-mapped
                || (seg[0..5] == [0, 0, 0, 0, 0] && seg[5] == 0xffff && is_internal_ip(mapped_v4))
        }
    }
}

/// 通过文件魔数识别头像图片类型，返回 (扩展名, MIME)。
pub fn detect_image_type(bytes: &[u8]) -> Option<(&'static str, &'static str)> {
    if bytes.starts_with(&[0x89, b'P', b'N', b'G', 0x0d, 0x0a, 0x1a, 0x0a]) {
        return Some(("png", "image/png"));
    }
    if bytes.starts_with(&[0xff, 0xd8, 0xff]) {
        return Some(("jpg", "image/jpeg"));
    }
    if bytes.len() >= 12 && &bytes[0..4] == b"RIFF" && &bytes[8..12] == b"WEBP" {
        return Some(("webp", "image/webp"));
    }
    None
}

/// 下载并校验头像：限时、限大小、content-type 与魔数双重校验。
pub async fn fetch_avatar(
    client: &reqwest::Client,
    url_str: &str,
    api_base: &str,
) -> anyhow::Result<(Vec<u8>, &'static str)> {
    let url = validate_avatar_url(url_str, api_base)?;
    let mut resp = client
        .get(url)
        .timeout(AVATAR_TIMEOUT)
        .send()
        .await
        .context("avatar request failed")?;
    if !resp.status().is_success() {
        bail!("avatar server returned {}", resp.status());
    }
    if let Some(content_type) = resp
        .headers()
        .get(reqwest::header::CONTENT_TYPE)
        .and_then(|v| v.to_str().ok())
    {
        let mime = content_type.split(';').next().unwrap_or("").trim();
        if !matches!(
            mime,
            "image/png" | "image/jpeg" | "image/jpg" | "image/webp"
        ) {
            bail!("unsupported avatar content-type: {mime}");
        }
    }
    if resp
        .content_length()
        .is_some_and(|len| len as usize > MAX_AVATAR_BYTES)
    {
        bail!("avatar exceeds {MAX_AVATAR_BYTES} bytes");
    }
    let mut bytes = Vec::new();
    while let Some(chunk) = resp.chunk().await.context("avatar read failed")? {
        if bytes.len() + chunk.len() > MAX_AVATAR_BYTES {
            bail!("avatar exceeds {MAX_AVATAR_BYTES} bytes");
        }
        bytes.extend_from_slice(&chunk);
    }
    if bytes.is_empty() {
        bail!("empty avatar body");
    }
    let (ext, mime) = detect_image_type(&bytes)
        .ok_or_else(|| anyhow!("avatar content is not a supported image"))?;
    if let Some(content_type) = resp
        .headers()
        .get(reqwest::header::CONTENT_TYPE)
        .and_then(|v| v.to_str().ok())
    {
        let declared = content_type.split(';').next().unwrap_or("").trim();
        let normalized = if declared == "image/jpg" {
            "image/jpeg"
        } else {
            declared
        };
        if normalized != mime {
            bail!("avatar content-type does not match file magic");
        }
    }
    Ok((bytes, ext))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn detects_supported_image_magic() {
        assert_eq!(
            detect_image_type(b"\x89PNG\r\n\x1a\nrest").unwrap().0,
            "png"
        );
        assert_eq!(detect_image_type(b"\xff\xd8\xff\xe0rest").unwrap().0, "jpg");
        assert_eq!(
            detect_image_type(b"RIFF\x00\x00\x00\x00WEBP").unwrap().0,
            "webp"
        );
        assert!(detect_image_type(b"<svg></svg>").is_none());
        assert!(detect_image_type(b"").is_none());
    }

    #[test]
    fn validates_avatar_url_scheme_and_internal_hosts() {
        let api = "https://chat.example.com";
        assert!(validate_avatar_url("https://chat.example.com/a.png", api).is_ok());
        assert!(validate_avatar_url("https://cdn.example.com/a.png", api).is_ok());
        assert!(validate_avatar_url("http://127.0.0.1:9000/a.png", api).is_err());
        assert!(validate_avatar_url("http://10.0.0.5/a.png", api).is_err());
        assert!(validate_avatar_url("http://169.254.169.254/latest", api).is_err());
        assert!(validate_avatar_url("http://localhost/a.png", api).is_err());
        assert!(validate_avatar_url("file:///etc/passwd", api).is_err());
        assert!(validate_avatar_url("https://user:pass@cdn.example.com/a.png", api).is_err());
        // 本地开发时允许同主机头像服务（不同端口）。
        let local_api = "http://127.0.0.1:25597";
        assert!(validate_avatar_url("http://127.0.0.1:9000/a.png", local_api).is_ok());
    }
}
