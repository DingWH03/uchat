use std::net::SocketAddr;
use std::sync::Arc;
use std::time::Duration;

use axum::{
    Router,
    body::Body,
    extract::{ConnectInfo, Request, State},
    http::{
        HeaderMap, HeaderName, HeaderValue, Method, StatusCode, header,
    },
    middleware::{self, Next},
    response::{IntoResponse, Redirect, Response},
    routing::get,
};
use log::{error, info};
use serde_json::json;

const INDEX_HTML: &str = include_str!("../../../admin/index.html");
const APP_JS: &str = include_str!("../../../admin/app.js");
const STYLE_CSS: &str = include_str!("../../../admin/style.css");

const MAX_PROXY_BODY_BYTES: usize = 2 * 1024 * 1024;
const PROXIED_AUTH_PATHS: &[&str] = &["/auth/login", "/auth/logout", "/auth/check_session"];

struct ProxyState {
    upstream: String,
    client: reqwest::Client,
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
    PROXIED_AUTH_PATHS.contains(&path)
        || path == "/manager"
        || path.starts_with("/manager/")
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
    if let Ok(forwarded) = reqwest::header::HeaderValue::from_str(&peer.ip().to_string()) {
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

    let status = StatusCode::from_u16(response.status().as_u16())
        .unwrap_or(StatusCode::BAD_GATEWAY);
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
async fn main() -> Result<(), Box<dyn std::error::Error>> {
    env_logger::init();

    let listen = std::env::var("UCHAT_ADMIN_LISTEN")
        .unwrap_or_else(|_| "127.0.0.1:25600".to_string())
        .parse::<SocketAddr>()
        .expect("UCHAT_ADMIN_LISTEN 必须是合法的监听地址，如 127.0.0.1:25600");
    let upstream = std::env::var("UCHAT_ADMIN_UPSTREAM")
        .unwrap_or_else(|_| "http://127.0.0.1:25598".to_string());
    let parsed_upstream = url::Url::parse(&upstream)
        .expect("UCHAT_ADMIN_UPSTREAM 必须是合法的 http(s) URL");
    if !matches!(parsed_upstream.scheme(), "http" | "https") {
        panic!("UCHAT_ADMIN_UPSTREAM 仅支持 http/https");
    }
    let upstream = upstream.trim_end_matches('/').to_string();

    let client = reqwest::Client::builder()
        .connect_timeout(Duration::from_secs(3))
        .timeout(Duration::from_secs(20))
        .redirect(reqwest::redirect::Policy::none())
        .build()?;

    let state = Arc::new(ProxyState { upstream, client });
    let app = build_app(state);
    let listener = tokio::net::TcpListener::bind(listen).await?;
    info!("管理面板服务监听 http://{}（管理 API 上游 {}）", listen, parsed_upstream);
    let service = app.into_make_service_with_connect_info::<SocketAddr>();
    axum::serve(listener, service).await?;
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;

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
        assert_eq!(
            response.headers().get("x-frame-options").unwrap(),
            "DENY"
        );
        assert!(response
            .headers()
            .get("content-security-policy")
            .unwrap()
            .to_str()
            .unwrap()
            .contains("default-src 'self'"));
    }
}
