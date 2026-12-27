use axum::{
    http::{header, HeaderValue},
    response::{IntoResponse, Response},
};

const INDEX_HTML: &str = include_str!("../../../admin/index.html");
const APP_JS: &str = include_str!("../../../admin/app.js");
const STYLE_CSS: &str = include_str!("../../../admin/style.css");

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

pub async fn index() -> Response {
    static_response(INDEX_HTML, "text/html; charset=utf-8")
}

pub async fn app_js() -> Response {
    static_response(APP_JS, "application/javascript; charset=utf-8")
}

pub async fn style_css() -> Response {
    static_response(STYLE_CSS, "text/css; charset=utf-8")
}

#[cfg(test)]
mod tests {
    use super::{APP_JS, INDEX_HTML, STYLE_CSS};

    #[test]
    fn admin_assets_are_embedded_and_self_contained() {
        assert!(INDEX_HTML.contains("Uchat 管理面板"));
        assert!(INDEX_HTML.contains("/admin/app.js"));
        assert!(INDEX_HTML.contains("/admin/style.css"));
        assert!(APP_JS.contains("/manager/online/tree"));
        assert!(APP_JS.contains("/manager/message/privite"));
        assert!(STYLE_CSS.contains("--primary"));
        // 面板不引用外部 CDN 资源，避免内网/受限网络不可用。
        assert!(!INDEX_HTML.contains("https://"));
    }
}
