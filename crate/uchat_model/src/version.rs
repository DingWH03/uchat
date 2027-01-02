//! 发布版本、协议版本与客户端兼容性工具。
//!
//! 版本策略：发布版本（Release Version）由 `VERSION`/Cargo/Flutter 共享；
//! 协议版本独立由 `frame::VERSION` 维护；服务端通过配置的
//! `min_client_version` 与协议版本校验客户端兼容性。

/// 当前发布版本（与 VERSION/Cargo/Flutter 同步）。
pub const RELEASE_VERSION: &str = env!("CARGO_PKG_VERSION");

/// 默认客户端升级地址。
pub const UPGRADE_URL: &str = "https://github.com/DingWH03/uchat/releases/latest";

/// 解析 `MAJOR.MINOR.PATCH`，忽略 `-pre`/`+build` 后缀。
pub fn parse_semver(version: &str) -> Option<(u64, u64, u64)> {
    let core = version.trim().split(['-', '+']).next()?;
    let mut parts = core.split('.');
    let major = parts.next()?.parse().ok()?;
    let minor = parts.next()?.parse().ok()?;
    let patch = parts.next()?.parse().ok()?;
    if parts.next().is_some() {
        return None;
    }
    Some((major, minor, patch))
}

/// 判断客户端版本是否满足最低版本要求；非法版本号视为不兼容。
pub fn client_version_supported(client_version: &str, min_client_version: &str) -> bool {
    let (Some(client), Some(min)) = (
        parse_semver(client_version),
        parse_semver(min_client_version),
    ) else {
        return false;
    };
    client >= min
}

/// 返回客户端与服务器兼容性错误；`None` 表示兼容。
pub fn compatibility_error(
    client_version: &str,
    client_protocol: u8,
    server_protocol: u8,
    min_client_version: &str,
) -> Option<String> {
    if client_protocol != server_protocol {
        return Some(format!(
            "客户端协议版本 v{client_protocol} 与服务器协议版本 v{server_protocol} 不兼容，请升级客户端或联系管理员"
        ));
    }
    if !client_version_supported(client_version, min_client_version) {
        return Some(format!(
            "客户端版本 {client_version} 低于最低支持版本 {min_client_version}，请升级客户端"
        ));
    }
    None
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn semver_comparison_supports_prerelease_and_build_suffix() {
        assert!(client_version_supported("1.0.5", "1.0.5"));
        assert!(client_version_supported("1.1.0+12", "1.0.5"));
        assert!(client_version_supported("2.0.0-beta.1", "1.0.5"));
        assert!(!client_version_supported("1.0.4", "1.0.5"));
        assert!(!client_version_supported("1.0", "1.0.5"));
        assert!(!client_version_supported("bad", "1.0.5"));
        assert!(!client_version_supported("1.0.5", "bad"));
        assert!(compatibility_error("1.0.5", 5, 5, "1.0.5").is_none());
        assert!(compatibility_error("1.0.4", 5, 5, "1.0.5").is_some());
        assert!(compatibility_error("1.0.5", 4, 5, "1.0.5").is_some());
    }
}
