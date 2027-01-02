# 运维、监控与故障处理

> 完整生产部署（Docker Compose、复用 PostgreSQL/Redis/RustFS、OpenResty/1Panel 证书、备份升级与排障）见 [Wiki 部署手册](wiki/deployment.md)；用户侧说明见 [Wiki 用户手册](wiki/user-guide.md)。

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
| `uchat_push_suppressed_total` | 因全局关闭/免打扰/静默时段/分类关闭/会话静音被抑制的推送数量 |
| `uchat_archived_messages_total` | 保留策略归档迁移的消息总数 |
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

- 服务端协议当前为 v5；旧版协议客户端发送帧时服务端返回 `ServerMessage::Error { code: 426 }` 提示升级并关闭连接，服务端日志记录版本不匹配；升级服务端前应同步发布新版客户端；
- 数据库升级前先备份；使用 `tools/upgrade_drill.sh` 可在本地 Docker PostgreSQL 上演练“v1.0.2（v1~v6）→ 当前（v1~v13）”迁移并校验旧数据/索引/新增表保留；
- 推送队列在 v7 增加租约字段，多实例部署无需额外全局锁；v8 死信表随迁移自动创建；v9~v13 依次增加互动/群禁言/通知偏好/搜索归档/审计表与好友申请历史表；
- 版本兼容、最低客户端版本与旧 Release 清理见 [Wiki 版本策略](wiki/versioning.md)；`/meta/version` 与 `/healthz` 返回当前协议/数据库 schema/最低客户端版本，缺失版本头或低于最低版本返回 426。
- 生产 Docker 升级、回滚、备份与排障见 [Wiki 部署手册](wiki/deployment.md)。

## 5. 本地性能基线

见 `tools/loadtest/README.md`。压测时同时观察 `/metrics`，基线与回归对比至少记录 HTTP p95/p99、WS 连接/ACK、广播耗时、推送积压与媒体拒绝数。

## 6. v1.0.4 新增数据与运维

- PostgreSQL 迁移 v9 新增：`group_members.muted_until`、`ugroups.mute_all`、`message_reactions`、`message_favorites`、`pinned_messages`、`user_notification_settings`、`conversation_mutes`。
- 客户端 SQLite schema 升至 v5，新增 `message_reactions` 本地缓存。
- 媒体预签名直传（MinIO/S3）需要客户端能访问 `[minio].base_url`/预签名 endpoint；若对象存储仅内网可达，客户端自动回退到服务端 multipart 上传。直传未提交对象由孤儿清理任务在 24 小时后回收。
- 协议当前为 v5；旧版帧返回 426 升级提示。

## 7. v1.1.0 与 v1.0.5 新增数据与运维

- PostgreSQL 迁移 v10：启用 `pg_trgm`，为 `messages.message`/`ugroup_messages.message` 增加 GIN 三元组索引，新增 `messages_archive`/`ugroup_messages_archive` 归档表；升级需要数据库账号具备 `CREATE EXTENSION pg_trgm` 权限（PostgreSQL 官方镜像默认允许超级用户/数据库 owner 执行）。
- 消息保留策略：`config.toml` 中 `[archive] retention_days = 30` 启用后台每日归档（默认 0 禁用）；归档任务每批 500 条，最多 200 批/次，清理对应表情回应/收藏/置顶记录；原始历史仍可通过 `*_archive` 表查询，备份恢复脚本整库导出会包含归档表。
- PostgreSQL 迁移 v11：通知设置新增 `notify_private`、`notify_group`、`quiet_start_minute`、`quiet_end_minute`、`timezone_offset_minutes`。静默时段按用户提供的分钟偏移换算本地时间，支持跨午夜（如 22:00-07:00）。
- PostgreSQL 迁移 v12：新增只追加审计表 `audit_logs`（登录/注销/远程下线/禁言/群文件删除等），管理员通过 `GET /manager/audit-logs?limit=&offset=&action=` 查询。
- PostgreSQL 迁移 v13：新增 `friend_request_history` 表保存好友申请处理历史（accepted/rejected 与申请/处理时间）；好友申请概览接口 `GET /friend/requests/overview` 返回待处理收到/发出与历史记录；升级后旧待处理申请不受影响。
- 管理员推送死信管理：`GET /manager/push/dead-letters` 查看、`POST /manager/push/dead-letters/retry?id=` 重新入队、`DELETE /manager/push/dead-letters?id=` 删除。
- Windows 发布流水线支持可选 Authenticode 签名：配置 `WINDOWS_SIGN_PFX_BASE64`、`WINDOWS_SIGN_PFX_PASSWORD`、可选 `WINDOWS_SIGN_TIMESTAMP_URL`；未配置则构建未签名产物并输出 warning。
