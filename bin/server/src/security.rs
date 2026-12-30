use async_trait::async_trait;
use std::collections::{HashMap, VecDeque};
use std::net::IpAddr;
#[cfg(feature = "redis-support")]
use std::sync::Arc;
use std::sync::Mutex;
use std::time::{Duration, Instant};
use uuid::Uuid;

/// 当前密码哈希成本。登录成功时会把旧的低成本哈希透明升级。
pub const BCRYPT_COST: u32 = 12;

pub const LOGIN_MAX_FAILURES: usize = 10;
pub const LOGIN_WINDOW: Duration = Duration::from_secs(5 * 60);

pub fn hash_password(password: &str) -> Result<String, bcrypt::BcryptError> {
    bcrypt::hash(password, BCRYPT_COST)
}

pub fn verify_password(password: &str, hash: &str) -> Result<bool, bcrypt::BcryptError> {
    bcrypt::verify(password, hash)
}

/// 在阻塞线程池中执行 CPU 密集型 bcrypt 哈希，避免占用异步运行时线程。
pub async fn hash_password_blocking(password: String) -> Result<String, String> {
    tokio::task::spawn_blocking(move || hash_password(&password))
        .await
        .map_err(|e| format!("hash task failed: {e}"))?
        .map_err(|e| e.to_string())
}

/// 在阻塞线程池中执行 bcrypt 校验。
pub async fn verify_password_blocking(password: String, hash: String) -> Result<bool, String> {
    tokio::task::spawn_blocking(move || verify_password(&password, &hash))
        .await
        .map_err(|e| format!("verify task failed: {e}"))?
        .map_err(|e| e.to_string())
}

/// 解析 bcrypt 哈希中的 cost 并判断是否需要重新哈希。
pub fn password_needs_rehash(hash: &str) -> bool {
    let bytes = hash.as_bytes();
    if bytes.len() < 6 || bytes[0] != b'$' {
        return true;
    }
    let cost = std::str::from_utf8(&bytes[4..6])
        .ok()
        .and_then(|s| s.parse::<u32>().ok());
    match cost {
        Some(cost) => cost < BCRYPT_COST,
        None => true,
    }
}

/// 生成 256-bit 随机性会话令牌（两个 UUID v4 拼接为 64 位十六进制字符串）。
pub fn generate_session_token() -> String {
    format!("{}{}", Uuid::new_v4().simple(), Uuid::new_v4().simple())
}

/// 简单的内存登录失败限速器（按 IP，滑动窗口）。
#[cfg_attr(feature = "session-redis", allow(dead_code))]
#[derive(Default)]
pub struct LoginRateLimiter {
    failures: Mutex<HashMap<IpAddr, VecDeque<Instant>>>,
}

#[cfg_attr(feature = "session-redis", allow(dead_code))]
impl LoginRateLimiter {
    pub fn is_limited(&self, ip: IpAddr) -> bool {
        self.is_limited_at(ip, Instant::now())
    }

    pub fn record_failure(&self, ip: IpAddr) {
        self.record_failure_at(ip, Instant::now());
    }

    pub fn reset(&self, ip: IpAddr) {
        let mut failures = self
            .failures
            .lock()
            .unwrap_or_else(|poisoned| poisoned.into_inner());
        failures.remove(&ip);
    }

    fn is_limited_at(&self, ip: IpAddr, now: Instant) -> bool {
        let mut failures = self
            .failures
            .lock()
            .unwrap_or_else(|poisoned| poisoned.into_inner());
        let Some(entries) = failures.get_mut(&ip) else {
            return false;
        };
        while entries
            .front()
            .is_some_and(|t| now.duration_since(*t) >= LOGIN_WINDOW)
        {
            entries.pop_front();
        }
        if entries.is_empty() {
            failures.remove(&ip);
            return false;
        }
        entries.len() >= LOGIN_MAX_FAILURES
    }

    fn record_failure_at(&self, ip: IpAddr, now: Instant) {
        let mut failures = self
            .failures
            .lock()
            .unwrap_or_else(|poisoned| poisoned.into_inner());
        let entries = failures.entry(ip).or_default();
        while entries
            .front()
            .is_some_and(|t| now.duration_since(*t) >= LOGIN_WINDOW)
        {
            entries.pop_front();
        }
        entries.push_back(now);
    }
}

/// 登录失败限速后端抽象：内存实现用于单实例/测试，Redis 实现用于多实例共享限速。
#[async_trait]
pub trait LoginRateLimitBackend: Send + Sync {
    async fn is_limited(&self, ip: IpAddr) -> bool;
    async fn record_failure(&self, ip: IpAddr);
    async fn reset(&self, ip: IpAddr);
}

#[cfg_attr(feature = "session-redis", allow(dead_code))]
#[derive(Default)]
pub struct MemoryLoginRateLimiter {
    inner: LoginRateLimiter,
}

#[async_trait]
impl LoginRateLimitBackend for MemoryLoginRateLimiter {
    async fn is_limited(&self, ip: IpAddr) -> bool {
        self.inner.is_limited(ip)
    }

    async fn record_failure(&self, ip: IpAddr) {
        self.inner.record_failure(ip);
    }

    async fn reset(&self, ip: IpAddr) {
        self.inner.reset(ip);
    }
}

#[cfg(feature = "redis-support")]
pub struct RedisLoginRateLimiter {
    redis: Arc<crate::redis::RedisClient>,
}

#[cfg(feature = "redis-support")]
impl RedisLoginRateLimiter {
    pub fn new(redis: Arc<crate::redis::RedisClient>) -> Self {
        Self { redis }
    }

    fn key(ip: IpAddr) -> String {
        format!("login_fail:{}", ip)
    }
}

#[cfg(feature = "redis-support")]
#[async_trait]
impl LoginRateLimitBackend for RedisLoginRateLimiter {
    async fn is_limited(&self, ip: IpAddr) -> bool {
        match self.redis.get(&Self::key(ip)).await {
            Ok(Some(value)) => value
                .parse::<usize>()
                .map(|count| count >= LOGIN_MAX_FAILURES)
                .unwrap_or(false),
            _ => false,
        }
    }

    async fn record_failure(&self, ip: IpAddr) {
        let _ = self
            .redis
            .incr_with_expire(&Self::key(ip), LOGIN_WINDOW.as_secs() as i64)
            .await;
    }

    async fn reset(&self, ip: IpAddr) {
        let _ = self.redis.del(&Self::key(ip)).await;
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::net::Ipv4Addr;

    #[test]
    fn password_hash_uses_current_cost_and_detects_old_cost() {
        let hash = hash_password("correct horse battery staple").unwrap();
        assert_eq!(&hash[4..6], "12");
        assert!(verify_password("correct horse battery staple", &hash).unwrap());
        assert!(!verify_password("wrong", &hash).unwrap());
        assert!(!password_needs_rehash(&hash));
        assert!(password_needs_rehash("$2b$04$abcdefghijklmnopqrstuv"));
        assert!(password_needs_rehash("not-a-bcrypt-hash"));
    }

    #[test]
    fn session_token_is_256_bit_hex_and_unique() {
        let a = generate_session_token();
        let b = generate_session_token();
        assert_eq!(a.len(), 64);
        assert!(a.bytes().all(|c| c.is_ascii_hexdigit()));
        assert_ne!(a, b);
    }

    #[test]
    fn rate_limiter_counts_failures_in_window() {
        let limiter = LoginRateLimiter::default();
        let ip = IpAddr::V4(Ipv4Addr::LOCALHOST);
        let start = Instant::now();
        for i in 0..LOGIN_MAX_FAILURES {
            assert!(!limiter.is_limited_at(ip, start + Duration::from_secs(i as u64)));
            limiter.record_failure_at(ip, start + Duration::from_secs(i as u64));
        }
        assert!(limiter.is_limited_at(ip, start + Duration::from_secs(LOGIN_MAX_FAILURES as u64)));
        // 窗口过期后解除限制
        assert!(!limiter.is_limited_at(
            ip,
            start + LOGIN_WINDOW + Duration::from_secs(LOGIN_MAX_FAILURES as u64)
        ));
        // 手动重置立即解除
        limiter.record_failure(ip);
        limiter.reset(ip);
        assert!(!limiter.is_limited(ip));
    }
}
