use axum::http::HeaderValue;

/// 构造登录成功下发的 session Cookie。
pub fn session_cookie_header(session_id: &str, max_age_secs: i64, secure: bool) -> String {
    let mut value = format!(
        "session_id={}; Path=/; HttpOnly; SameSite=Lax; Max-Age={}",
        session_id, max_age_secs
    );
    if secure {
        value.push_str("; Secure");
    }
    value
}

/// 构造退出登录时清除 session Cookie 的 Set-Cookie 值。
pub fn clear_session_cookie_header(secure: bool) -> String {
    let mut value =
        "session_id=; Path=/; HttpOnly; SameSite=Lax; Max-Age=0; Expires=Thu, 01 Jan 1970 00:00:00 GMT"
            .to_string();
    if secure {
        value.push_str("; Secure");
    }
    value
}

pub fn to_header_value(cookie: &str) -> Option<HeaderValue> {
    HeaderValue::from_str(cookie).ok()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn session_cookie_has_secure_defaults_and_configurable_flags() {
        let plain = session_cookie_header("abc", 7200, false);
        assert!(plain.contains("session_id=abc"));
        assert!(plain.contains("HttpOnly"));
        assert!(plain.contains("SameSite=Lax"));
        assert!(plain.contains("Max-Age=7200"));
        assert!(!plain.contains("Secure"));

        let secure = session_cookie_header("abc", 60, true);
        assert!(secure.contains("Max-Age=60"));
        assert!(secure.ends_with("; Secure"));
    }

    #[test]
    fn clear_cookie_expires_immediately() {
        let plain = clear_session_cookie_header(false);
        assert!(plain.contains("session_id="));
        assert!(plain.contains("Max-Age=0"));
        assert!(plain.contains("Expires=Thu, 01 Jan 1970"));
        assert!(!plain.contains("Secure"));
        assert!(clear_session_cookie_header(true).ends_with("; Secure"));
    }
}
