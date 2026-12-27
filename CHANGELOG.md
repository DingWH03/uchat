# Changelog

All notable changes to this project will be documented in this file.

格式说明：

- Added：新功能
- Changed：变更/优化
- Fixed：修复
- Removed：删除/废弃
- Deprecated：标记为废弃

## [Unreleased]

### Events / Realtime (2026-12-27)
- 事件协议增加 `actor_user_id`，客户端可消费好友上下线并发出 `OnlineStatusChanged`。
- 服务端事件广播扩展到好友与同群成员，并通过 `redis.events` Pub/Sub 支持跨实例投递（消息广播同样走总线）。
- 事件 ID 单调递增、区分登录/登出事件，事件时间戳统一为毫秒。

### Client Reliability / Storage (2026-12-27)
- 客户端支持启动自动恢复会话、登录失效清理与网络错误保留。
- WebSocket 支持 wss/TLS、指数退避自动重连、连接状态事件与恢复后增量同步；退出/重置彻底清理连接任务。
- SQLite 使用 user_version 顺序迁移，旧 JSON 一次性导入；存储操作迁移到阻塞线程池。
- 头像下载增加超时、大小、类型/魔数、URL 安全校验与缓存清理；同步改为并发受限下载。
- 修复客户端默认服务器端口为 25597，并在主界面展示重连/断开状态。

### Security / Performance (2026-12-27)
- 移除服务端全局业务互斥锁，认证哈希迁移到阻塞线程池，提升并发能力。
- 群聊接口增加成员授权校验；消息/用户名/密码/群名/头像增加输入与大小限制；头像校验文件魔数与安全文件名；内部错误响应脱敏。
- 事件 `event_id` 改为单调递增，退出登录使用独立 `LoginOut` 事件类型。

### Added

- 新增独立 Rust 管理服务 `bin/admin`（`uchat-admin`）与 `admin/` Web 面板模块：同源代理 `/auth`、`/manager` 到主服务内部管理监听，支持管理员登录、在线用户/会话、用户/好友/角色与聊天记录管理；增加 Origin/CSRF 校验与安全响应头。
- 服务端消息增量接口（after）支持 `limit` 参数（默认 500，裁剪到 1..=500）与可选 `after_id` keyset 游标；登录成功下发带 `HttpOnly; SameSite=Lax; Max-Age` 的 `session_id` Cookie。
- 客户端新增 SQLite 本地缓存、增量同步、事件广播、Cookie Jar 会话保持；同步游标使用 `(timestamp, message_id)` 并在单事务中写消息与游标。
- Flutter 端新增 Riverpod 状态管理、主框架/会话/通讯录/我的页面、服务器地址设置与聊天消息组件；消息时间戳统一按毫秒显示。
- 服务端新增配置/安全模块：配置 Debug 脱敏、bcrypt cost 12 透明升级、256-bit 随机会话令牌、登录失败限速、Cookie Secure/清除、session 日志指纹。

### Changed

- 主服务拆分监听：公网端口不再暴露 `/manager/**` 与 `/admin/**`；新增 `[admin]` 内部管理监听（默认 `127.0.0.1:25598`，可禁用），仅信任内部管理监听器上的 `X-Forwarded-For`。
- 清理仓库遗留：移除未加入 workspace 的 `bin/client`、未使用的 `lib/uchat_client/src/ffi` 与 `flutter_rust_bridge` 依赖、空 `event_manager` 模块与未使用的状态模型文件。
- Flutter 登录页与聊天页重构，业务访问改为 repository/provider 结构；新增生成绑定。
- WebSocket 数据通道统一为二进制 `FrameCodec` 帧，服务端/客户端拒绝文本业务帧，并增加帧/消息/事件长度与边界校验。
- 管理后台 `/manager/` 改为仅管理员可访问的只读概览，不再执行写操作或输出原始 session_id。
- SQLite `messages` 主键改为 `(is_group, message_id)` 并自动迁移旧单列主键库，防止私聊/群聊 ID 冲突。

### 安全

- 修复 `/manager/` 未鉴权访问；移除日志中的密码、原始 session 与配置密钥输出；认证错误响应统一脱敏。

### 已知问题

- 阶段 1 P0 已实现并有 Rust 单元测试覆盖，但真实 PostgreSQL/MySQL/WebSocket 集成与 Flutter 完整门禁仍待基础设施与网络环境验证；详见 `docs/iteration-plan.md`。

## [1.0.0] - 2025-07-06

### Added

- 发布第一个正式版本
- 支持 RESTful API 和 WebSocket 长通信连接支持
- 使用 Redis, Mysql 和 Minio。
