# 性能基线压测脚本

基于 [k6](https://k6.io/) 的最小可复现基线，用于量化 A1 指标与 A2/A3 热路径优化效果。

## 前置

1. 启动服务端（PostgreSQL + Redis + MinIO/本地存储）并应用迁移 v7；
2. 确保测试账号密码策略满足服务端要求（默认脚本密码 `loadtest-pass-123`）；
3. 内部管理监听可通过 `/metrics` 抓取指标（默认 `http://127.0.0.1:25598/metrics`）；
4. 安装 k6（建议 `>= 0.50`，支持 WebSocket 二进制发送）。

## 运行

```bash
# HTTP：注册/登录/会话检查/同步读/变更拉取
k6 run -e BASE_URL=http://127.0.0.1:25597 -e USERS=50 -e VUS=20 -e DURATION=30s \
  tools/loadtest/http.js

# WebSocket：私聊发送 + ACK 计数
k6 run -e BASE_URL=http://127.0.0.1:25597 -e USERS=20 -e VUS=10 -e DURATION=30s \
  tools/loadtest/ws.js
```

每次压测期间同时采集服务端指标：

```bash
curl -s http://127.0.0.1:25598/metrics > /tmp/uchat-metrics.txt
grep -E 'uchat_ws_connections|uchat_messages_total|uchat_broadcast|uchat_http_request_duration' /tmp/uchat-metrics.txt
```

## 关键观察指标

- HTTP：`http_req_duration` p95/p99、`uchat_http_responses_total{status="5xx"}`；
- WS：在线连接 `uchat_ws_connections`、消息计数 `uchat_messages_total{scope="private"}`、ACK 计数；
- 群广播：`uchat_broadcast_duration_ms_sum/count`、`uchat_broadcast_recipients_total`（A3 后单次群发只应触发一次 Pub/Sub）；
- 推送：`uchat_push_outbox_pending`、`uchat_push_delivered_total/failed_total`；
- 媒体：`uchat_media_uploads_total`、`uchat_media_upload_rejected_total`。

## 本地基线记录模板

| 日期 | 场景 | VUs | 请求/消息速率 | p95 | p99 | 错误率 | 备注 |
|------|------|-----|---------------|-----|-----|--------|------|
| 2026-12-31 | HTTP 同步读 | 20 | 待填 | 待填 | 待填 | 待填 | 优化后对比 |
| 2026-12-31 | WS 私聊发送 | 10 | 待填 | 待填 | 待填 | 待填 | 同机 PG/Redis |

> 压测请仅针对本地/测试环境，不要在公开生产实例上运行。
