# 下一轮迭代计划：性能优化（A）+ 功能扩展（B）

- 状态：进行中（2026-12-31 开工）
- 数据库策略：**仅维护 PostgreSQL**；MySQL 代码与迁移冻结在 v1.0.2 状态，新表/列/索引/查询只新增 PostgreSQL 迁移与实现，待后续需要时再同步 MySQL。
- 关联文档：[improvement-directions.md](improvement-directions.md)、[iteration-plan.md](iteration-plan.md)、[architecture.md](architecture.md)

## A. 性能优化与架构重构

| 编号 | 任务 | 验收 |
|------|------|------|
| A1 | Prometheus 指标与请求 ID 贯穿 | 内部管理监听新增 `/metrics`，输出请求计数/延迟、WS 连接数、消息发送、广播\n/推送/outbox 指标；响应保留 `x-request-id` |
| A2 | WS 消息热路径去掉逐条 Redis session 查询 | WS 连接握手认证后携带 user_id，每 30s 至少复验一次；正常消息发送不再触发 `check_session` |
| A3 | 群聊/事件广播优化 | 本地维护 user→session 索引，`EventBus` 批量投递；Redis session 实现不再对每个接收者执行 SMEMBERS |
| A4 | 媒体上传限制与拷贝优化 | 媒体大小上限 25 MiB，拒绝超限；分块读取而非整段缓冲；S3 上传避免额外 `Vec` 拷贝 |
| A5 | PostgreSQL 索引与推送队列多实例安全 | 新增 PG 迁移 v7：消息变更/会话索引、push_outbox 锁字段与声明式领取（`FOR UPDATE SKIP LOCKED`）、过期锁自动回收 |
| A6 | 性能基线与压测脚本 | 新增 `tools/loadtest/`（k6 HTTP/WS 脚本与使用说明），记录本地基线命令和关键指标 |
| A7 | 架构拆分 | `api/request/message` 按 send/edit/read/media/changes 拆模块；消息 DB 代码按职责拆分/收敛；保持现有 API 行为兼容 |

## B. 功能扩展

| 编号 | 任务 | 验收 |
|------|------|------|
| B1 | 回复/引用消息 | `SessionMessage`/DB/WS/客户端/Flutter 支持 `reply_to_message_id`，消息气泡展示引用摘要，长按可回复；协议版本升至 v4 |
| B2 | @提及 | 群消息携带 `mentions: Vec<UserId>`；服务端校验仅保留群成员；客户端输入 `@用户名` 自动识别，推送/前台提示包含提及信息 |
| B3 | 群加入审批 | `/group/join` 改为提交申请；新增待审批列表/同意/拒绝接口；管理员/群主审批后入群并缓存失效 |
| B4 | 群公告 | 群资料增加 `announcement`；管理员/群主可修改；聊天页顶部展示公告 |
| B5 | 本地消息搜索 | SQLite 本地搜索接口（关键字/会话过滤/分页），FRB 与 Flutter 搜索页面，支持点击结果进入会话 |

## 推进顺序

1. 先提交本计划与数据库策略说明；
2. 完成 A1~A7 并验证（Rust 单测/clippy/本地 server/PostgreSQL）；
3. 完成 B1~B5（后端迁移/接口/WS、Rust 客户端、Flutter UI 与测试）；
4. 更新 OpenAPI、文档与 CHANGELOG，跑全量验证后提交。
