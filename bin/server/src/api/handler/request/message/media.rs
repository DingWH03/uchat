use axum::{Extension, extract::multipart::Multipart, response::IntoResponse};
use axum_extra::extract::TypedHeader;
use bytes::{Bytes, BytesMut};
use headers::Cookie;
use log::warn;
use uchat_model::request::{MediaCommitRequest, MediaUploadTicketRequest, RequestResponse};

use crate::api::handler::auth::auth_with_session;
use crate::api::request::utils::MAX_MEDIA_BYTES;
use crate::metrics::METRICS;
use crate::server::AppState;

/// 上传并发送媒体消息（multipart: peer_id, is_group, file）。
/// 上传并发送媒体消息（multipart: peer_id / is_group / file）
#[utoipa::path(
    post,
    path = "/message/media",
    request_body(content_type = "multipart/form-data", description = "peer_id, is_group, file"),
    responses(
        (status = 200, description = "发送成功", body = uchat_model::request::RequestResponse<uchat_model::SessionMessage>),
        (status = 400, description = "表单或文件非法", body = uchat_model::request::RequestResponse<uchat_model::Empty>),
        (status = 401, description = "认证失败", body = uchat_model::request::RequestResponse<uchat_model::Empty>),
        (status = 403, description = "非群成员", body = uchat_model::request::RequestResponse<uchat_model::Empty>)
    ),
    tag = "request/message"
)]
pub async fn handle_send_media(
    Extension(state): Extension<AppState>,
    TypedHeader(cookies): TypedHeader<Cookie>,
    mut multipart: Multipart,
) -> impl IntoResponse {
    auth_with_session(&state, &cookies, move |req, uid| async move {
        let mut peer_id: Option<u32> = None;
        let mut is_group: Option<bool> = None;
        let mut file: Option<(String, Bytes)> = None;

        loop {
            match multipart.next_field().await {
                Ok(Some(mut field)) => {
                    let name = field.name().unwrap_or("").to_string();
                    match name.as_str() {
                        "peer_id" => {
                            match field.text().await {
                                Ok(text) => peer_id = text.trim().parse::<u32>().ok(),
                                Err(e) => {
                                    warn!("读取 peer_id 失败: {}", e);
                                    return uchat_model::request::RequestResponse::<uchat_model::SessionMessage>::bad_request("表单格式错误");
                                }
                            }
                        }
                        "is_group" => {
                            match field.text().await {
                                Ok(text) => is_group = Some(matches!(text.trim(), "true" | "1")),
                                Err(e) => {
                                    warn!("读取 is_group 失败: {}", e);
                                    return uchat_model::request::RequestResponse::<uchat_model::SessionMessage>::bad_request("表单格式错误");
                                }
                            }
                        }
                        "file" => {
                            let file_name = field.file_name().unwrap_or("file").to_string();
                            let mut buf = BytesMut::new();
                            loop {
                                match field.chunk().await {
                                    Ok(Some(chunk)) => {
                                        if buf.len().saturating_add(chunk.len()) > MAX_MEDIA_BYTES {
                                            METRICS.media_rejected();
                                            return uchat_model::request::RequestResponse::<uchat_model::SessionMessage>::bad_request("媒体文件大小超出限制（最大 25 MiB）");
                                        }
                                        buf.extend_from_slice(&chunk);
                                    }
                                    Ok(None) => break,
                                    Err(e) => {
                                        warn!("读取媒体文件失败: {}", e);
                                        return uchat_model::request::RequestResponse::<uchat_model::SessionMessage>::bad_request("读取上传文件失败");
                                    }
                                }
                            }
                            file = Some((file_name, buf.freeze()));
                        }
                        _ => {}
                    }
                }
                Ok(None) => break,
                Err(e) => {
                    warn!("解析媒体 multipart 失败: {}", e);
                    return uchat_model::request::RequestResponse::<uchat_model::SessionMessage>::bad_request("表单格式错误");
                }
            }
        }

        let Some(peer_id) = peer_id else {
            return uchat_model::request::RequestResponse::<uchat_model::SessionMessage>::bad_request("缺少 peer_id");
        };
        let Some(is_group) = is_group else {
            return uchat_model::request::RequestResponse::<uchat_model::SessionMessage>::bad_request("缺少 is_group");
        };
        let Some((file_name, bytes)) = file else {
            return uchat_model::request::RequestResponse::<uchat_model::SessionMessage>::bad_request("缺少 file");
        };

        req.send_media(uid, peer_id, is_group, &file_name, &bytes).await
    })
    .await
}

/// 创建媒体直传票据（预签名 PUT 或指示回退服务端上传）
#[utoipa::path(
    post,
    path = "/message/media/ticket",
    request_body = MediaUploadTicketRequest,
    responses(
        (status = 200, description = "创建成功", body = RequestResponse<uchat_model::MediaUploadTicket>),
        (status = 400, description = "参数非法", body = RequestResponse<uchat_model::Empty>),
        (status = 401, description = "认证失败", body = RequestResponse<uchat_model::Empty>)
    ),
    tag = "request/message"
)]
pub async fn handle_media_ticket(
    Extension(state): Extension<AppState>,
    TypedHeader(cookies): TypedHeader<Cookie>,
    axum::Json(payload): axum::Json<MediaUploadTicketRequest>,
) -> impl IntoResponse {
    auth_with_session(&state, &cookies, move |req, uid| async move {
        req.create_media_upload_ticket(uid, &payload).await
    })
    .await
}

/// 提交媒体直传结果并广播消息
#[utoipa::path(
    post,
    path = "/message/media/commit",
    request_body = MediaCommitRequest,
    responses(
        (status = 200, description = "发送成功", body = RequestResponse<uchat_model::SessionMessage>),
        (status = 400, description = "对象非法", body = RequestResponse<uchat_model::Empty>),
        (status = 401, description = "认证失败", body = RequestResponse<uchat_model::Empty>)
    ),
    tag = "request/message"
)]
pub async fn handle_media_commit(
    Extension(state): Extension<AppState>,
    TypedHeader(cookies): TypedHeader<Cookie>,
    axum::Json(payload): axum::Json<MediaCommitRequest>,
) -> impl IntoResponse {
    auth_with_session(&state, &cookies, move |req, uid| async move {
        req.commit_media_upload(uid, &payload).await
    })
    .await
}
