use std::net::{IpAddr, SocketAddr};
use std::sync::Arc;
use std::time::Duration;

use axum::{
    Router,
    body::Body,
    extract::{ConnectInfo, Request, State},
    http::{HeaderMap, HeaderName, HeaderValue, Method, StatusCode, header},
    middleware::{self, Next},
    response::{IntoResponse, Redirect, Response},
    routing::get,
};
use log::{error, info};
use serde_json::json;
use std::path::PathBuf;

const INDEX_HTML: &str = include_str!("../../../admin/index.html");
const APP_JS: &str = include_str!("../../../admin/app.js");
const STYLE_CSS: &str = include_str!("../../../admin/style.css");

const MAX_PROXY_BODY_BYTES: usize = 2 * 1024 * 1024;
const PROXIED_AUTH_PATHS: &[&str] = &["/auth/login", "/auth/logout", "/auth/check_session"];

struct ProxyState {
    upstream: String,
    client: reqwest::Client,
    trusted_proxies: Vec<IpNet>,
}

/// 可信代理 CIDR 范围，用于多级反向代理下解析 X-Forwarded-For。
#[derive(Clone, Debug, PartialEq, Eq)]
enum IpNet {
    V4 { network: u32, mask: u32 },
    V6 { network: u128, mask: u128 },
}

impl IpNet {
    fn parse(raw: &str) -> Result<Self, String> {
        let raw = raw.trim();
        if raw.is_empty() {
            return Err("empty proxy entry".to_string());
        }
        let (addr_part, prefix_part) = match raw.split_once('/') {
            Some((addr, prefix)) => (addr, Some(prefix)),
            None => (raw, None),
        };
        let ip: IpAddr = addr_part
            .parse()
            .map_err(|_| format!("invalid IP in trusted proxy: {raw}"))?;
        match ip {
            IpAddr::V4(v4) => {
                let max = 32u8;
                let prefix = parse_prefix(prefix_part, max)?;
                let bits = u32::from(v4);
                let mask = if prefix == 0 {
                    0
                } else {
                    !0u32 << (32 - prefix)
                };
                Ok(IpNet::V4 {
                    network: bits & mask,
                    mask,
                })
            }
            IpAddr::V6(v6) => {
                let max = 128u8;
                let prefix = parse_prefix(prefix_part, max)?;
                let bits = u128::from(v6);
                let mask = if prefix == 0 {
                    0
                } else {
                    !0u128 << (128 - prefix)
                };
                Ok(IpNet::V6 {
                    network: bits & mask,
                    mask,
                })
            }
        }
    }

    fn contains(&self, ip: IpAddr) -> bool {
        match (self, ip) {
            (IpNet::V4 { network, mask }, IpAddr::V4(v4)) => (u32::from(v4) & mask) == *network,
            (IpNet::V6 { network, mask }, IpAddr::V6(v6)) => (u128::from(v6) & mask) == *network,
            _ => false,
        }
    }
}

fn parse_prefix(prefix: Option<&str>, max: u8) -> Result<u8, String> {
    match prefix {
        None => Ok(max),
        Some(p) => {
            let value: u8 = p.parse().map_err(|_| format!("invalid CIDR prefix: {p}"))?;
            if value > max {
                return Err(format!("CIDR prefix out of range: {p}"));
            }
            Ok(value)
        }
    }
}

fn parse_trusted_proxies(raw: &str) -> Result<Vec<IpNet>, String> {
    raw.split(',')
        .map(str::trim)
        .filter(|s| !s.is_empty())
        .map(IpNet::parse)
        .collect()
}

fn is_trusted_proxy(ip: IpAddr, trusted: &[IpNet]) -> bool {
    trusted.iter().any(|net| net.contains(ip))
}

/// 解析真实客户端 IP：
/// - 对端不是可信代理时直接使用对端地址并忽略伪造的 X-Forwarded-For；
/// - 对端是可信代理时从右向左剥离可信代理链，取第一个非可信地址。
fn resolve_client_ip(peer: IpAddr, headers: &HeaderMap, trusted: &[IpNet]) -> IpAddr {
    if !is_trusted_proxy(peer, trusted) {
        return peer;
    }
    let mut chain = Vec::new();
    for value in headers.get_all("x-forwarded-for") {
        if let Ok(text) = value.to_str() {
            for part in text.split(',') {
                if let Ok(ip) = part.trim().parse::<IpAddr>() {
                    chain.push(ip);
                }
            }
        }
    }
    chain.push(peer);
    let mut chosen = peer;
    for ip in chain.into_iter().rev() {
        chosen = ip;
        if !is_trusted_proxy(ip, trusted) {
            return ip;
        }
    }
    chosen
}

fn static_response(body: &'static str, content_type: &'static str) -> Response {
    (
        [
            (header::CONTENT_TYPE, HeaderValue::from_static(content_type)),
            (header::CACHE_CONTROL, HeaderValue::from_static("no-cache")),
        ],
        body,
    )
        .into_response()
}

async fn redirect_to_admin() -> Redirect {
    Redirect::to("/admin/")
}

async fn index() -> Response {
    static_response(INDEX_HTML, "text/html; charset=utf-8")
}

async fn app_js() -> Response {
    static_response(APP_JS, "application/javascript; charset=utf-8")
}

async fn style_css() -> Response {
    static_response(STYLE_CSS, "text/css; charset=utf-8")
}

async fn healthz() -> Response {
    static_response("ok", "text/plain; charset=utf-8")
}

fn security_headers_response(mut response: Response) -> Response {
    let headers = response.headers_mut();
    headers.insert(
        HeaderName::from_static("x-content-type-options"),
        HeaderValue::from_static("nosniff"),
    );
    headers.insert(
        HeaderName::from_static("x-frame-options"),
        HeaderValue::from_static("DENY"),
    );
    headers.insert(
        HeaderName::from_static("referrer-policy"),
        HeaderValue::from_static("no-referrer"),
    );
    headers.insert(
        HeaderName::from_static("content-security-policy"),
        HeaderValue::from_static(
            "default-src 'self'; script-src 'self'; style-src 'self' 'unsafe-inline'; \
             img-src 'self' data:; connect-src 'self'; frame-ancestors 'none'; base-uri 'none'; \
             form-action 'self'",
        ),
    );
    response
}

async fn security_headers(req: Request, next: Next) -> Response {
    security_headers_response(next.run(req).await)
}

fn json_error(status: StatusCode, message: &str) -> Response {
    let body = json!({
        "status": false,
        "code": status.as_u16(),
        "message": message,
        "data": null,
    })
    .to_string();
    (
        status,
        [(header::CONTENT_TYPE, "application/json; charset=utf-8")],
        body,
    )
        .into_response()
}

fn is_proxy_path(path: &str) -> bool {
    PROXIED_AUTH_PATHS.contains(&path) || path == "/manager" || path.starts_with("/manager/")
}

fn is_same_origin(headers: &HeaderMap) -> bool {
    let Some(host) = headers
        .get(header::HOST)
        .and_then(|value| value.to_str().ok())
    else {
        return false;
    };
    let Some(source) = headers
        .get(header::ORIGIN)
        .or_else(|| headers.get(header::REFERER))
        .and_then(|value| value.to_str().ok())
    else {
        return false;
    };
    let Ok(url) = url::Url::parse(source) else {
        return false;
    };
    let Some(hostname) = url.host_str() else {
        return false;
    };
    let authority = match url.port() {
        Some(port) => format!("{}:{}", hostname, port),
        None => hostname.to_string(),
    };
    authority.eq_ignore_ascii_case(host.trim())
}

fn is_state_changing(method: &Method) -> bool {
    !matches!(*method, Method::GET | Method::HEAD | Method::OPTIONS)
}

fn skip_request_header(name: &str) -> bool {
    matches!(
        name.to_ascii_lowercase().as_str(),
        "host"
            | "content-length"
            | "connection"
            | "keep-alive"
            | "proxy-connection"
            | "transfer-encoding"
            | "upgrade"
            | "te"
            | "trailer"
            | "x-forwarded-for"
            | "x-forwarded-proto"
            | "x-real-ip"
            | "forwarded"
    )
}

fn skip_response_header(name: &str) -> bool {
    matches!(
        name.to_ascii_lowercase().as_str(),
        "content-length"
            | "connection"
            | "keep-alive"
            | "proxy-connection"
            | "transfer-encoding"
            | "upgrade"
    )
}

async fn proxy_handler(
    State(state): State<Arc<ProxyState>>,
    ConnectInfo(peer): ConnectInfo<SocketAddr>,
    req: Request,
) -> Response {
    let path = req.uri().path().to_string();
    if !is_proxy_path(&path) {
        return json_error(StatusCode::NOT_FOUND, "未找到请求路径");
    }
    let method = req.method().clone();
    if is_state_changing(&method) && !is_same_origin(req.headers()) {
        return json_error(StatusCode::FORBIDDEN, "拒绝跨站请求（Origin 校验失败）");
    }

    let query = req
        .uri()
        .query()
        .map(|q| format!("?{q}"))
        .unwrap_or_default();
    let target = format!("{}{}{}", state.upstream, path, query);
    let reqwest_method = match reqwest::Method::from_bytes(method.as_str().as_bytes()) {
        Ok(method) => method,
        Err(_) => return json_error(StatusCode::BAD_REQUEST, "不支持的 HTTP 方法"),
    };

    let mut upstream_headers = reqwest::header::HeaderMap::new();
    for (name, value) in req.headers() {
        if skip_request_header(name.as_str()) {
            continue;
        }
        let Ok(header_name) = reqwest::header::HeaderName::from_bytes(name.as_str().as_bytes())
        else {
            continue;
        };
        let Ok(header_value) = reqwest::header::HeaderValue::from_bytes(value.as_bytes()) else {
            continue;
        };
        upstream_headers.append(header_name, header_value);
    }
    let client_ip = resolve_client_ip(peer.ip(), req.headers(), &state.trusted_proxies);
    if let Ok(forwarded) = reqwest::header::HeaderValue::from_str(&client_ip.to_string()) {
        upstream_headers.insert("x-forwarded-for", forwarded);
    }

    let body = match axum::body::to_bytes(req.into_body(), MAX_PROXY_BODY_BYTES).await {
        Ok(body) => body,
        Err(_) => return json_error(StatusCode::PAYLOAD_TOO_LARGE, "请求体超过大小限制"),
    };

    let response = match state
        .client
        .request(reqwest_method, &target)
        .headers(upstream_headers)
        .body(body.to_vec())
        .send()
        .await
    {
        Ok(response) => response,
        Err(e) => {
            error!("代理管理 API 请求失败: {} {} -> {}", method, path, e);
            return json_error(StatusCode::BAD_GATEWAY, "管理 API 不可用");
        }
    };

    let status =
        StatusCode::from_u16(response.status().as_u16()).unwrap_or(StatusCode::BAD_GATEWAY);
    let upstream_response_headers = response.headers().clone();
    let bytes = match response.bytes().await {
        Ok(bytes) => bytes,
        Err(e) => {
            error!("读取管理 API 响应失败: {} {}: {}", method, path, e);
            return json_error(StatusCode::BAD_GATEWAY, "管理 API 响应读取失败");
        }
    };

    let mut out = Response::builder()
        .status(status)
        .body(Body::from(bytes))
        .unwrap_or_else(|_| Response::new(Body::empty()));
    {
        let out_headers = out.headers_mut();
        for (name, value) in upstream_response_headers.iter() {
            if skip_response_header(name.as_str()) {
                continue;
            }
            let Ok(header_name) = HeaderName::from_bytes(name.as_str().as_bytes()) else {
                continue;
            };
            let Ok(header_value) = HeaderValue::from_bytes(value.as_bytes()) else {
                continue;
            };
            out_headers.append(header_name, header_value);
        }
    }
    out
}

fn build_app(state: Arc<ProxyState>) -> Router {
    Router::new()
        .route("/", get(redirect_to_admin))
        .route("/admin", get(index))
        .route("/admin/", get(index))
        .route("/admin/app.js", get(app_js))
        .route("/admin/style.css", get(style_css))
        .route("/healthz", get(healthz))
        .fallback(proxy_handler)
        .layer(middleware::from_fn(security_headers))
        .with_state(state)
}

#[tokio::main]
async fn main() {
    match run().await {
        Ok(()) => {}
        Err(e) => {
            error!("管理面板服务启动失败: {e}");
            eprintln!("管理面板服务启动失败: {e}");
            uchat_logging::shutdown();
            std::process::exit(1);
        }
    }
    uchat_logging::shutdown();
}

fn init_logging() {
    let default_level = if cfg!(debug_assertions) {
        uchat_logging::LogLevel::Debug
    } else {
        uchat_logging::LogLevel::Info
    };
    if let Err(e) = uchat_logging::init_from_env(
        "uchat-admin",
        Some(PathBuf::from("logs")),
        default_level,
        true,
    ) {
        eprintln!("[log] 初始化失败: {e}");
    }
}

async fn run() -> Result<(), Box<dyn std::error::Error>> {
    init_logging();

    let listen = std::env::var("UCHAT_ADMIN_LISTEN")
        .unwrap_or_else(|_| "127.0.0.1:25600".to_string())
        .parse::<SocketAddr>()
        .map_err(|e| format!("UCHAT_ADMIN_LISTEN 必须是合法的监听地址，如 127.0.0.1:25600: {e}"))?;
    let upstream = std::env::var("UCHAT_ADMIN_UPSTREAM")
        .unwrap_or_else(|_| "http://127.0.0.1:25598".to_string());
    let parsed_upstream = url::Url::parse(&upstream)
        .map_err(|e| format!("UCHAT_ADMIN_UPSTREAM 必须是合法的 http(s) URL: {e}"))?;
    if !matches!(parsed_upstream.scheme(), "http" | "https") {
        return Err("UCHAT_ADMIN_UPSTREAM 仅支持 http/https".into());
    }
    let upstream = upstream.trim_end_matches('/').to_string();
    let trusted_raw = std::env::var("UCHAT_ADMIN_TRUSTED_PROXIES").unwrap_or_default();
    let trusted_proxies = parse_trusted_proxies(&trusted_raw)
        .map_err(|e| format!("UCHAT_ADMIN_TRUSTED_PROXIES 配置非法: {e}"))?;

    let client = reqwest::Client::builder()
        .connect_timeout(Duration::from_secs(3))
        .timeout(Duration::from_secs(20))
        .redirect(reqwest::redirect::Policy::none())
        .build()?;

    let state = Arc::new(ProxyState {
        upstream,
        client,
        trusted_proxies,
    });
    let app = build_app(state);
    let listener = tokio::net::TcpListener::bind(listen).await?;
    info!(
        "管理面板服务监听 http://{}（管理 API 上游 {}）",
        listen, parsed_upstream
    );
    let service = app.into_make_service_with_connect_info::<SocketAddr>();
    axum::serve(listener, service)
        .with_graceful_shutdown(shutdown_signal())
        .await?;
    info!("管理面板服务已退出");
    Ok(())
}

async fn shutdown_signal() {
    let ctrl_c = async {
        let _ = tokio::signal::ctrl_c().await;
    };
    #[cfg(unix)]
    let terminate = async {
        match tokio::signal::unix::signal(tokio::signal::unix::SignalKind::terminate()) {
            Ok(mut signal) => {
                signal.recv().await;
            }
            Err(_) => std::future::pending::<()>().await,
        }
    };
    #[cfg(not(unix))]
    let terminate = std::future::pending::<()>();
    tokio::select! {
        _ = ctrl_c => {},
        _ = terminate => {},
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::net::{Ipv4Addr, Ipv6Addr};

    #[test]
    fn embedded_admin_assets_are_self_contained() {
        assert!(INDEX_HTML.contains("Uchat 管理面板"));
        assert!(INDEX_HTML.contains("/admin/app.js"));
        assert!(INDEX_HTML.contains("/admin/style.css"));
        assert!(APP_JS.contains("/manager/online/tree"));
        assert!(APP_JS.contains("/manager/message/privite"));
        assert!(STYLE_CSS.contains("--primary"));
        assert!(!INDEX_HTML.contains("https://"));
    }

    #[test]
    fn proxy_paths_are_allowlisted() {
        assert!(is_proxy_path("/auth/login"));
        assert!(is_proxy_path("/auth/logout"));
        assert!(is_proxy_path("/auth/check_session"));
        assert!(is_proxy_path("/manager"));
        assert!(is_proxy_path("/manager/user/list"));
        assert!(!is_proxy_path("/admin/app.js"));
        assert!(!is_proxy_path("/user/me"));
        assert!(!is_proxy_path("/manager-evil"));
    }

    #[test]
    fn same_origin_requires_matching_host_and_source() {
        let mut headers = HeaderMap::new();
        headers.insert(header::HOST, HeaderValue::from_static("127.0.0.1:25600"));
        assert!(!is_same_origin(&headers));

        headers.insert(
            header::ORIGIN,
            HeaderValue::from_static("http://127.0.0.1:25600"),
        );
        assert!(is_same_origin(&headers));

        headers.insert(
            header::ORIGIN,
            HeaderValue::from_static("http://evil.example:25600"),
        );
        assert!(!is_same_origin(&headers));

        headers.remove(header::ORIGIN);
        headers.insert(
            header::REFERER,
            HeaderValue::from_static("http://127.0.0.1:25600/admin/"),
        );
        assert!(is_same_origin(&headers));
    }

    #[test]
    fn security_headers_are_added() {
        let response = security_headers_response((StatusCode::OK, "ok").into_response());
        assert_eq!(response.headers().get("x-frame-options").unwrap(), "DENY");
        assert!(
            response
                .headers()
                .get("content-security-policy")
                .unwrap()
                .to_str()
                .unwrap()
                .contains("default-src 'self'")
        );
    }

    #[test]
    fn trusted_proxy_cidr_parsing() {
        let nets = parse_trusted_proxies("127.0.0.1,10.0.0.0/8,::1,2001:db8::/32").unwrap();
        assert_eq!(nets.len(), 4);
        assert!(nets[0].contains(IpAddr::V4(Ipv4Addr::LOCALHOST)));
        assert!(nets[1].contains("10.1.2.3".parse().unwrap()));
        assert!(!nets[1].contains("11.0.0.1".parse().unwrap()));
        assert!(nets[2].contains(IpAddr::V6(Ipv6Addr::LOCALHOST)));
        assert!(nets[3].contains("2001:db8::1".parse().unwrap()));
        assert!(parse_trusted_proxies("10.0.0.0/33").is_err());
        assert!(parse_trusted_proxies("not-an-ip").is_err());
    }

    #[test]
    fn proxy_chain_resolution_strips_trusted_hops() {
        let trusted = parse_trusted_proxies("127.0.0.1,10.0.0.0/8").unwrap();
        let mut headers = HeaderMap::new();
        headers.insert(
            "x-forwarded-for",
            HeaderValue::from_static("203.0.113.9, 10.1.1.2, 127.0.0.1"),
        );
        let client = resolve_client_ip("10.2.2.2".parse().unwrap(), &headers, &trusted);
        assert_eq!(client, "203.0.113.9".parse::<IpAddr>().unwrap());
    }

    #[test]
    fn untrusted_peer_cannot_spoof_forwarded_for() {
        let trusted = parse_trusted_proxies("10.0.0.0/8").unwrap();
        let mut headers = HeaderMap::new();
        headers.insert("x-forwarded-for", HeaderValue::from_static("203.0.113.9"));
        let peer: IpAddr = "198.51.100.7".parse().unwrap();
        assert_eq!(resolve_client_ip(peer, &headers, &trusted), peer);
    }
}
