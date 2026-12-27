use crate::{api::handler::auth::auth_with_session, server::AppState, utils::detect_image_type};
use axum::Extension;
use axum::body::Bytes;
use axum::extract::multipart::Multipart;
use axum::response::IntoResponse;
use axum_extra::extract::TypedHeader;
use headers::Cookie;
use log::{debug, warn};
use uchat_model::{Empty, request::RequestResponse};

const MAX_AVATAR_BYTES: usize = 2 * 1024 * 1024;

/// 上传头像（multipart 文件）
/// 返回上传后的头像 URL
#[utoipa::path(
    post,
    path = "/user/avatar",
    request_body(
        content_type = "multipart/form-data",
        description = "头像文件"
    ),
    responses(
        (status = 200, description = "头像上传成功", body = RequestResponse<String>),
        (status = 401, description = "未认证", body = RequestResponse<Empty>),
        (status = 400, description = "上传失败", body = RequestResponse<Empty>)
    ),
    tag = "request/user"
)]
pub async fn handle_upload_avatar(
    Extension(state): Extension<AppState>,
    TypedHeader(cookies): TypedHeader<Cookie>,
    mut multipart: Multipart,
) -> impl IntoResponse {
    debug!("处理更新用户头像请求");

    auth_with_session(&state, &cookies, move |req, uid| async move {
        let mut file_bytes: Option<Bytes> = None;
        let mut claimed_content_type = String::new();

        loop {
            match multipart.next_field().await {
                Ok(Some(field)) => {
                    if field.name() != Some("file") {
                        continue;
                    }
                    claimed_content_type = field
                        .content_type()
                        .unwrap_or("application/octet-stream")
                        .to_string();
                    match field.bytes().await {
                        Ok(bytes) => file_bytes = Some(bytes),
                        Err(e) => {
                            warn!("读取头像 multipart 失败: {}", e);
                            return RequestResponse::<String>::bad_request("读取上传文件失败");
                        }
                    }
                    break;
                }
                Ok(None) => break,
                Err(e) => {
                    warn!("解析头像 multipart 失败: {}", e);
                    return RequestResponse::<String>::bad_request("上传表单格式错误");
                }
            }
        }

        let Some(bytes) = file_bytes else {
            return RequestResponse::<String>::bad_request("未找到有效的文件字段");
        };
        if bytes.is_empty() {
            return RequestResponse::<String>::bad_request("上传文件为空");
        }
        if bytes.len() > MAX_AVATAR_BYTES {
            return RequestResponse::<String>::bad_request("头像文件不能超过 2 MiB");
        }

        let allowed_claimed = ["image/png", "image/jpeg", "image/jpg", "image/webp"];
        if !allowed_claimed
            .iter()
            .any(|t| claimed_content_type.starts_with(t))
        {
            return RequestResponse::<String>::bad_request("仅支持上传 PNG/JPEG/WebP 格式图片");
        }

        let Some(detected) = detect_image_type(&bytes) else {
            return RequestResponse::<String>::bad_request("文件内容格式不合法");
        };
        if !allowed_claimed.contains(&detected) {
            return RequestResponse::<String>::bad_request("文件内容格式不合法");
        }
        debug!("识别的文件类型: {}", detected);
        let ext = match detected {
            "image/png" => "png",
            "image/webp" => "webp",
            _ => "jpg",
        };
        let safe_file_name = format!("avatar.{ext}");

        req.update_avatar(uid, &bytes, &safe_file_name, detected)
            .await
    })
    .await
}
