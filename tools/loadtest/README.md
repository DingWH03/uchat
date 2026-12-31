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

## 本地基线记录（2026-12-31，Docker PostgreSQL 16 + Redis 7 + 本地存储）

环境：同机 Docker `postgres:16-alpine` / `redis:7-alpine`，服务端 v1.0.3 debug 构建，`USERS=10`。

| 日期 | 场景 | VUs | 请求/消息速率 | p95 | p99 | 错误率 | 备注 |
|------|------|-----|---------------|-----|-----|--------|------|
| 2026-12-31 | HTTP 同步读（20s） | 10 | 5900 req / 158.4 req/s（1176 iter） | 1.66 ms | 2.01 ms | 0% | register/login + 5 个同步接口；脚本阈值通过 |
| 2026-12-31 | WS 私聊发送（15s，200ms 间隔） | 5 | 491 msg / 13.57 msg/s，490 ACK | 连接 2.93 ms | — | 0% checks 失败 | `uchat_messages_total{scope="private"}=491`，`broadcasts_total=491`，ACK 计数 490 |

复现命令：

```bash
k6 run -e BASE_URL=http://127.0.0.1:25697 -e USERS=10 -e VUS=10 -e DURATION=20s -e SLEEP=0.2 tools/loadtest/http.js
k6 run -e BASE_URL=http://127.0.0.1:25697 -e USERS=10 -e VUS=5 -e DURATION=15s -e INTERVAL_MS=200 -e MAX_MS=10000 tools/loadtest/ws.js
```

> 注：远程数据库/VPN 环境延迟会显著高于本地 Docker 基线（例如同脚本远程基础设施 p95 ~0.6s），对比时需保持环境一致。

> 压测请仅针对本地/测试环境，不要在公开生产实例上运行。
