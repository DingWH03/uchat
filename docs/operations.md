# 运维、监控与故障处理

## 1. 指标与监控

内部管理监听（默认 `127.0.0.1:25598`，不暴露公网）提供 `GET /metrics`（Prometheus 文本格式），包含：

| 指标 | 说明 |
|------|------|
| `uchat_http_requests_total` / `uchat_http_responses_total{status="2xx/4xx/5xx"}` | HTTP 请求与状态分类 |
| `uchat_http_request_duration_seconds_*` | HTTP 延迟直方图 |
| `uchat_ws_connections` / `uchat_ws_connections_total` | WS 在线连接数与累计建立数 |
| `uchat_ws_frames_received_total` / `uchat_ws_frames_sent_total` | WS 帧收发计数 |
| `uchat_messages_total{scope="private\|group"}` / `uchat_message_errors_total` | 消息发送与错误 |
| `uchat_broadcasts_total` / `uchat_broadcast_recipients_total` / `uchat_broadcast_duration_ms_sum/count` | 广播次数/收件人数/耗时 |
| `uchat_push_outbox_pending` / `uchat_push_enqueued_total` / `uchat_push_delivered_total` / `uchat_push_failed_total` / `uchat_push_skipped_total` | 推送队列与投递 |
| `uchat_push_dead_letter_total` | 超过最大重试次数转入死信表的数量 |
| `uchat_push_suppressed_total` | 因全局关闭/免打扰/会话静音被抑制的推送数量 |
| `uchat_media_uploads_total` / `uchat_media_upload_bytes_total` / `uchat_media_upload_rejected_total` | 媒体上传 |
| `uchat_media_thumbnails_total` | 缩略图生成成功数 |
| `uchat_media_cleanup_deleted_total` | 孤儿媒体清理删除数 |

`deploy/monitoring/` 提供最小 Prometheus + Grafana 配置：

```bash
cd deploy/monitoring
# 如主服务不在本机或管理口不是 127.0.0.1:25598，请先修改 prometheus.yml 的 targets
docker compose up -d
# Prometheus: http://127.0.0.1:9090
# Grafana:    http://127.0.0.1:3001（默认密码见 compose 环境变量 GRAFANA_ADMIN_PASSWORD）
```

告警规则见 `deploy/monitoring/uchat-alerts.yml`：5xx 比例 > 5%、P99 > 1s、推送积压 > 100 持续 10 分钟、出现死信、媒体拒绝激增。监控栈与主服务分离部署，生产请限制 Prometheus/Grafana 端口为内网访问。

## 2. 推送死信

PostgreSQL 迁移 v8 新增 `push_dead_letters`：

- worker 投递失败达到最大次数（5 次）或负载无法解析时，在事务内写入死信表并删除 outbox 项；
- 字段：`original_id`、`user_id`、`payload`、`attempts`、`last_error`、`failed_at`（毫秒时间戳）；
- 排查 SQL：

```sql
SELECT id, user_id, attempts, failed_at, last_error
FROM push_dead_letters
ORDER BY failed_at DESC
LIMIT 20;
```

确认设备 token 无效时可通过 `DELETE FROM push_tokens WHERE token = ...` 清理；修复后如确需重投，可按 payload 重新写入 `push_outbox`（注意先检查 `push_tokens` 与 provider 配置）。指标 `uchat_push_dead_letter_total` 增加会触发 `UchatPushDeadLetter` 告警。

## 3. 媒体缩略图与孤儿清理

- 服务器对 JPEG/PNG 图片使用 `image` crate 生成 320px JPEG 缩略图；WebP/GIF/视频在安装 `ffmpeg` 时尽力截取首帧作为缩略图；失败不阻塞消息发送；
- 缩略图遵循路径约定：`media/.../uuid.ext` -> `media/.../uuid_thumb.jpg`，客户端按 `_thumb.jpg` 推导 URL，加载失败回退原图；
- 后台清理任务每 6 小时运行（启动后 10 分钟首次运行），删除 `media/` 下超过 24 小时且未被任何非文本消息引用的对象（含缩略图）；仅 PostgreSQL 支持引用查询，其他后端会跳过并记录告警；
- 如部署在 MinIO/S3 上，请确保 bucket 生命周期策略不会与清理任务冲突（例如不要短于 24 小时删除 `media/` 前缀）。

## 4. 升级与协议兼容

- 服务端协议当前为 v4；旧版 v3 客户端发送帧时服务端返回 `ServerMessage::Error { code: 426 }` 提示升级并关闭连接，服务端日志记录版本不匹配；升级服务端前应同步发布新版客户端；
- 数据库升级前先备份；使用 `tools/upgrade_drill.sh` 可在本地 Docker PostgreSQL 上演练“v1.0.2（v1~v6）→ 当前（v1~v8）”迁移并校验旧数据保留；
- 推送队列在 v7 增加租约字段，多实例部署无需额外全局锁；v8 死信表随迁移自动创建。

## 5. 本地性能基线

见 `tools/loadtest/README.md`。压测时同时观察 `/metrics`，基线与回归对比至少记录 HTTP p95/p99、WS 连接/ACK、广播耗时、推送积压与媒体拒绝数。

## 6. v1.0.4 新增数据与运维

- PostgreSQL 迁移 v9 新增：`group_members.muted_until`、`ugroups.mute_all`、`message_reactions`、`message_favorites`、`pinned_messages`、`user_notification_settings`、`conversation_mutes`。
- 客户端 SQLite schema 升至 v5，新增 `message_reactions` 本地缓存。
- 媒体预签名直传（MinIO/S3）需要客户端能访问 `[minio].base_url`/预签名 endpoint；若对象存储仅内网可达，客户端自动回退到服务端 multipart 上传。直传未提交对象由孤儿清理任务在 24 小时后回收。
- 协议当前为 v5；旧版帧返回 426 升级提示。
