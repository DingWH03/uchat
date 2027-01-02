# Uchat 架构说明

本文描述当前仓库的代码结构、核心数据流、模块边界与已知风险。内容以当前实现为准，随代码同步维护；问题清单与后续计划见 [iteration-plan.md](iteration-plan.md)，开发与验证流程见 [development.md](development.md)，关键决策见 [adr/README.md](adr/README.md)。

## 1. 总体分层

```text
┌──────────────────────────────────────────────────────────────┐
│ Flutter UI  (flutter/uchat_app/lib)                          │
│  screens/      登录、主框架、会话/通讯录/我的、聊天页         │
│  providers/    Riverpod 状态与事件订阅                        │
│  repositories/ 对 Rust 核心/FRB API 的封装                    │
│  services/     本地设置（shared_preferences）                 │
│  widgets/      通用组件（Toast、头像、消息气泡等）            │
│  src/rust/     FRB 生成的 Dart 绑定（不要手改）               │
└───────────────────────────┬──────────────────────────────────┘
                            │ flutter_rust_bridge 2.13.0
┌───────────────────────────▼──────────────────────────────────┐
│ Rust Bridge  (flutter/uchat_app/rust)                        │
│  src/api.rs       全局客户端句柄、DTO、事件流/日志诊断注册    │
│  src/frb_generated.rs  生成代码（不要手改）                   │
│  根 Cargo workspace 成员（与后端共享 Cargo.lock）             │
└───────────────────────────┬──────────────────────────────────┘
                            │ path dependency
┌───────────────────────────▼──────────────────────────────────┐
│ Rust 核心库  (lib/uchat_client)                              │
│  api/     HTTP REST 客户端、Cookie Jar、媒体/已读/社交/推送   │
│  ws/      WebSocket（ws/wss）、心跳、读写循环与消息分发       │
│  event/   ClientEvent（含连接状态/在线状态）                  │
│  avatar/  头像 URL/魔数/大小校验与下载                        │
│  sync/    增量同步、消息变更补偿、已读上报、并发头像缓存      │
│  state/   AppState 快照                                       │
│  secure_store/ AES-256-GCM 加密会话文件（设备密钥 0600）      │
│  storage/ SQLite user_version v5、媒体 outbox、消息互动语义、本地搜索、旧导入 │
└───────────────────────────┬──────────────────────────────────┘
                            │ 共享契约
┌───────────────────────────▼──────────────────────────────────┐
│ 共享模型与基础设施                                           │
│  crate/uchat_model   REST DTO + WebSocket 二进制帧/事件模型  │
│  crate/uchat_logging 异步轮转日志、脱敏诊断、panic hook       │
└───────────────────────────┬──────────────────────────────────┘
                            │ 服务端依赖
┌───────────────────────────▼──────────────────────────────────┐
│ 服务端  (bin/server lib uchat_server + 薄 main, axum)        │
│  server/route     公网 API 与内部管理路由按监听器分离          │
│  api/handler/     HTTP/WS 提取器、鉴权包装与响应转换          │
│  api/request/     普通业务编排（用户/好友/群组/消息/会话）    │
│  api/manager/     管理后台业务编排                            │
│  db/              PostgreSQL 主维护（MySQL 冻结兼容）         │
│  session/         SessionManager：内存或 Redis                │
│  cache/           CacheManager：内存或 Redis                  │
│  storage/         MinIO/S3 或本地文件存储                     │
│  监听器1：公网 API（25597）；监听器2：内部管理 API（25598）   │
└───────────────┬───────────────────────┬──────────────────────┘
                │                       │
        PostgreSQL（主维护）         Redis / S3(MinIO/Silo)
                                        ▲
                                        │ 内部 HTTP API（仅内网/回环）
┌───────────────────────────────────────┴──────────────────────┐
│ 独立管理服务  (bin/admin, uchat-admin, axum)                  │
│  admin/ 静态面板（原生 HTML/CSS/JS，内嵌在 /admin/）          │
│  /auth/{login,logout,check_session}、/manager/** 同源代理     │
│  Origin/CSRF 校验、安全响应头、X-Forwarded-For 覆盖           │
└──────────────────────────▲───────────────────────────────────┘
                           │ 浏览器同源 Cookie（默认 127.0.0.1:25600）
                           │
                      Web 管理面板用户
```

补充说明：

- 根 `Cargo.toml` workspace 成员为 `bin/server`、`bin/admin`、`lib/uchat_client`、`crate/uchat_model`、`crate/uchat_logging` 与 `flutter/uchat_app/rust`；全部 Rust 目标共享根 `Cargo.lock`（`flutter/uchat_app/rust` 不再维护独立锁文件）。`admin/` 是独立 Web 管理面板静态模块（原生 HTML/CSS/JS，无 Node 构建链），由 `uchat-admin` 内嵌并通过 `/admin/` 提供。
- `bin/server` 同时提供库目标 `uchat_server`（`src/lib.rs`）与薄二进制入口 `src/main.rs`：模块可被集成测试/工具复用，`main` 负责 `--print-openapi`、配置、日志初始化与进程退出码。
- 主服务拆分为两个监听地址：`[server].address` 公网 API 不挂载 `/manager/**` 与 `/admin/**`；`[admin].address` 内部管理监听（默认 `127.0.0.1:25598`，可通过 `[admin].enabled=false` 关闭）只供 `uchat-admin` 访问。
- 已清理历史遗留：`bin/client`（未加入 workspace 的旧客户端）、`lib/uchat_client/src/ffi`（重复 FFI 封装）、未使用的 `flutter_rust_bridge` 依赖、空 `event_manager` 目录与未使用的状态模型文件均已移除。
- `flutter/uchat_app/rust` 是根 workspace 成员，通过 path 依赖引用 `lib/uchat_client` 等 crate；生成的 FRB 绑定与前端共享同一依赖锁，避免双锁漂移（见 ADR-0004）。
- 共享模型 crate 通过 `feature = "mysql"` / `feature = "postgres"` 条件编译数据库类型映射；客户端构建时不启用数据库 feature（`sqlx::Type` 等属性需条件编译，见 `crate/uchat_model/src/model.rs`）。

## 2. 核心数据流

### 2.1 登录与会话

```mermaid
sequenceDiagram
    participant UI as Flutter UI
    participant Bridge as FRB Bridge
    participant Client as uchat_client
    participant Server as uchat-server
    participant DB as PostgreSQL

    UI->>Bridge: login(userid, password)
    Bridge->>Client: UchatClient::login
    Client->>Server: POST /auth/login
    Server->>DB: 查询密码哈希与角色
    Server->>Server: bcrypt 校验 + 创建 session
    Server-->>Client: JSON data=session_id + Set-Cookie HttpOnly
    Client->>Server: GET /user/me（携带 Cookie）
    Client->>Client: 写入 AppState + SQLite sessions 表
    Client->>Server: 触发 SyncService::sync_all（打开会话时上报已读游标）
    Bridge-->>UI 启动自动登录: 读取本地 session → check_session → get_me → sync_all → connect_ws
```

- 服务端会话由 `SessionManagerTrait` 管理：默认 feature 使用 Redis（`session-redis`），关闭后可使用内存实现；会话默认过期时间 2 小时（可由 `[server].session_expire_secs` 配置，Redis 分支滑动刷新）。
- 登录成功时密码校验使用 bcrypt（`BCRYPT_COST = 12`，旧低成本哈希在登录成功后透明重哈希）；会话令牌改为 256-bit 随机性（两个 UUID v4 拼接为 64 位十六进制字符串，见 `server/src/security.rs`）。
- 登录 Cookie 通过 `session_cookie_header` 统一生成：`Path=/; HttpOnly; SameSite=Lax; Max-Age=<session_expire_secs>`，`[server].cookie_secure = true` 时附加 `Secure`；退出登录成功时下发 `Max-Age=0` 清除 Cookie。
- 登录按 IP 做滑动窗口失败限速（默认 5 分钟内最多 10 次失败，超限返回 429）；启用 `session-redis` 时使用 Redis 共享计数键 `login_fail:{ip}`（多实例生效），否则退化为内存实现；对“用户不存在”和“密码错误”统一返回认证失败，认证相关数据库内部错误不再回传客户端；日志中的 session 标识使用不可逆指纹（`session_fingerprint`）。
- 客户端 `ApiClient` 使用 `reqwest::cookie::Jar` 保存 `session_id`，登录成功时同时依赖 Set-Cookie 和本地兜底写入 Cookie；WebSocket 握手通过 Cookie 头携带 `session_id`。
- 客户端 `UchatClient::restore_session` 在启动（`init_client`）时从 AES-256-GCM 加密会话文件（`secure_store.rs`，设备密钥文件权限 `0600`）读取 session，恢复 Cookie 后调用 `/auth/check_session` 校验：401/403 清理本地会话，网络错误保留会话待重试；校验成功后恢复状态、同步并连接 WebSocket。旧版 SQLite `sessions` 明文数据会在启动时自动迁移到加密文件并清理。登录请求日志不含密码字段。

### 2.2 HTTP REST 请求（普通用户接口）

```mermaid
flowchart LR
    UI["Flutter UI / providers"] --> Repo["ChatRepository"]
    Repo --> Bridge["FRB api.rs"]
    Bridge --> Client["UchatClient / ApiClient"]
    Client --> Route["axum route"]
    Route --> Handler["api/handler/request/**"]
    Handler --> Auth["auth_with_session（读取 Cookie + 查 session）"]
    Auth --> Req["Arc<Request>（无全局业务锁）"]
    Req --> DB["DB trait（PostgreSQL；MySQL 冻结）"]
    Req --> Cache["CacheManager（内存/Redis）"]
    Req --> Storage["MinIO ObjectStorage"]
    Req --> Resp["RequestResponse<T>"]
```

- 路由按 `/auth`、`/user`、`/friend`、`/group`、`/message`、`/push` 分组挂载在公网监听器；`/manager/**` 与管理用 `/auth/*` 只挂载在内部管理监听器（见 `bin/server/src/server/route/` 的 `public_router` / `admin_router`）。
- 普通接口通过 `auth_with_session` 包装认证：从 Cookie 读取 `session_id`，调用 `SessionManagerTrait::check_session` 取得用户 ID，再把 `Arc<Request>` 与用户 ID 交给业务闭包。`AppState` 持有不可变 `Arc<Request>`/`Arc<Manager>`，已移除覆盖异步 I/O 的全局互斥锁；bcrypt 计算迁移到 `spawn_blocking`。
- 响应统一包装为 `RequestResponse<T> { status, code, message, data }`，其 `IntoResponse` 同时把 `code` 映射为 HTTP 状态码；认证与分页接口已改为脱敏错误提示，其余普通接口仍存在透传内部错误字符串的情况（`ISSUE-007` 继续清理）。
- 所有请求共享同一个请求上下文但无全局业务互斥锁；请求/管理操作带 `x-request-id` 与耗时日志，公网提供 `/healthz`/`/readyz`（检查数据库/会话/缓存），启动与关闭失败非零退出并支持 SIGINT/SIGTERM 优雅关闭。
- 远程基础设施延迟优化：联系人列表的数据库查询并发执行；好友在线状态批量查询在 Redis 实现中通过单次 pipeline（按 200 用户分批）获取 `user_sessions:*` 集合，避免 N 个好友产生 N 次串行/无界并发 Redis RTT；状态查询接口限制一次最多 500 个用户。离线推送则额外区分活跃 WebSocket 连接（Redis `ws_online:{user_id}` 集合，连接建立/断开维护），避免仅持有登录会话的后台/离线设备漏收推送。

### 2.3 管理后台接口与管理面板

- 管理 API（`/manager/**`）不挂载在公网 API 端口，只挂载在主服务的**内部管理监听器**（`[admin].address`，默认 `127.0.0.1:25598`）；`[admin].enabled=false` 可禁用。`/manager/**` 由统一 `require_admin` 中间件校验管理员会话（未登录 401、非管理员 403），并记录 `target="audit"` 的管理操作审计日志（方法/路径/状态/耗时/会话指纹）；handler 仍保留防御性校验。
- `GET /manager`（兼容 `/manager/`）的 `handle_admin_dashboard` 为**只读概览**：必须管理员会话访问；不再接受 `clear_all` / `remove_user` 等写操作 query；页面不输出原始 `session_id`（仅显示会话序号、IP、创建时间）。HTML 渲染有单元测试确保不泄露 session_id 与操作表单（`ISSUE-002`）。
- **独立管理服务 `bin/admin`（`uchat-admin`）**：axum 服务，默认监听 `127.0.0.1:25600`（`UCHAT_ADMIN_LISTEN`），上游 `http://127.0.0.1:25598`（`UCHAT_ADMIN_UPSTREAM`）。它内嵌 `admin/` 静态面板并通过 `/admin/`（及 `/admin/app.js`、`/admin/style.css`）提供；根路径 `/` 重定向到 `/admin/`；`/healthz` 返回健康文本。
- **同源代理与安全**：`uchat-admin` 仅代理白名单路径 `/auth/login`、`/auth/logout`、`/auth/check_session`、`/manager` 与 `/manager/**`；对 POST/DELETE 等状态变更校验 `Origin`/`Referer` 与请求 `Host` 同源；所有响应附加 CSP、`X-Content-Type-Options`、`X-Frame-Options`、`Referrer-Policy` 安全头；代理覆盖写 `X-Forwarded-For` 为连接对端地址，主服务仅在内部管理监听器中间件中信任该头（用于 session IP 与登录限速）。面板不直接连接 DB/Redis/S3。
- 面板支持管理员登录、概览统计、在线用户/会话管理、用户列表/详情/角色调整/删除、好友关系查看/删除、近期私聊/群聊消息查看/详情/删除；说明见 [admin/README.md](../admin/README.md)，决策见 [ADR-0003](adr/0003-admin-panel-service.md)。面板已迁移到 `material_ui`，并有基于真实 Chrome CDP 的自动化 E2E（`tools/admin_browser_e2e.mjs`）。
- 管理服务提供 `/healthz`；管理操作记录审计日志；多级可信代理链（`UCHAT_ADMIN_TRUSTED_PROXIES`）与真实 Chrome CDP 浏览器自动化 E2E（`tools/admin_browser_e2e.mjs`）已实现并实测通过。

### 2.4 WebSocket 实时通道与协议

按 [ADR-0002](adr/0002-websocket-protocol.md) 拍板结果，WebSocket 数据通道统一采用自定义二进制帧，REST 继续使用 JSON：

- 帧头固定 11 字节（当前协议版本 `VERSION=5`；v5 增加 `MessageReactionsUpdated`（kind 9）广播；v4 为私聊/群聊帧增加可选 `reply_to_message_id`，群聊增加 `mentions` 列表；v3 增加消息 ACK、编辑/撤回、输入状态帧，v2 事件载荷加入 `actor_user_id` 并新增媒体帧，旧版本帧会被明确拒绝）：

  ```text
  [ magic(2)="IM" | version(1)=5 | dir(1) | kind(1) | flags(2) | payload_len(4) | payload... ]
  ```

- `ClientMessage`（C2S）、`ServerMessage`（S2C）实现 `FrameCodec`；`ServerMessage` 支持文本/媒体私聊群聊、事件、ACK、消息更新（编辑/撤回）、输入状态与错误回执；`PublicEvent` 在 `ServerMessage::Event` 内使用独立二进制内容编码，并带 `actor_user_id` 可选字段。
- 编解码边界：`MAX_FRAME_PAYLOAD = 1 MiB`、`MAX_MESSAGE_BYTES = 16 KiB`、事件内容/字符串长度上限；拒绝截断帧、尾随字节、错误方向/kind、非法 UTF-8 与超限声明，长度校验发生在分配前。
- 服务端 `ws/mod.rs` 只处理 `Message::Binary` 并调用 `ClientMessage::from_frame`；收到 `Message::Text` 时记录告警并关闭连接。握手认证后的连接上下文携带 `user_id`，消息热路径直接调用 `*_as` 方法，每 30s 定时复验 session；`_assert_response` 兼容旧入口仍保留一次校验。服务端私聊/群聊消息与 `event_broadcast` 统一用 `ServerMessage::to_frame()` 生成 `Message::Binary` 广播。
- 客户端 `ws/mod.rs` 通过 `connect_async` 支持 `ws://`/`wss://`（rustls native roots，10s 连接超时），发送/接收二进制帧；读/写循环由 watch 取消信号停止。`UchatClient` 监督任务负责连接状态事件、断线指数退避重连（约 0.75s~30s 带抖动）、401/403 认证失败识别，以及重连成功后按游标补偿同步；`logout/reset_client` 中止监督任务并关闭连接。
- 协议编解码与边界已有单元测试（`crate/uchat_model/tests/protocol.rs`）；真实双客户端端到端测试通过（`UCHAT_LIVE_URL` 门控的 `live_e2e.rs`，覆盖好友申请、私聊/群聊、媒体消息、已读游标、群角色/踢人、事件、毫秒时间戳、keyset 游标、编辑/撤回增量、`client_id` 幂等重放、推送 token 与离线推送队列、回复/提及/入群审批/群公告/本地搜索）。v4 已落地引用回复、@提及、ACK/错误回执、编辑/撤回与输入状态；剩余可选项为显式能力协商（`ISSUE-001` 保持待验收）。

### 2.5 客户端增量同步与本地缓存

```mermaid
flowchart LR
    Login["登录成功 / connect_ws / 手动同步"] --> Sync["SyncService::sync_all"]
    Sync --> Contacts["sync_contacts：按更新时间戳拉取联系人"]
    Contacts --> SQLiteC["SQLite users/groups + sync_meta"]
    Sync --> Msgs["sync_messages：按 (timestamp, after_id) 游标分页拉取"]
    Msgs --> API["GET /message/*/after?timestamp=&after_id=&limit="]
    API --> SQLiteM["SQLite messages/conversations"]
    Sync --> Avatars["cache_avatars：最多 4 并发、限时限大小安全下载"]
    Avatars --> Files["data_dir/avatars/*"]
    SQLiteM --> Events["ClientEvent::NewMessage / ContactsUpdated / SyncCompleted"]
    Events --> FRB["register_event_listener StreamSink"]
    FRB --> Riverpod["providers 刷新会话/通讯录"]
```

- 本地 SQLite 表：`sync_meta`、`users`、`groups`、`conversations`、`messages`（含 `reply_to_message_id`/`mentions`）、`message_reactions`、`outbox`、`sessions`（旧版会话表仅用于迁移）；支持本地关键字/会话过滤/keyset 分页搜索；会话凭据保存在应用数据目录的加密文件（`secure_store.rs`），头像文件保存在 `avatars/`。`messages` 主键为 `(is_group, message_id)`（私聊/群聊各自序列的 message_id 不会互相覆盖），旧单列主键库在启动时自动迁移并保留数据。
- `Storage::new` 使用 `PRAGMA user_version` 顺序迁移（当前 v3）：v1 基线/旧主键兼容，v2 消息可靠性表与 `client_id`/状态列，v3 为 `outbox` 增加 `message_type`/`file_name`/`payload` 支持媒体离线补发；旧 JSON（`contacts.json`、`msg_u_*.json`、`msg_g_*.json`）在单事务内一次性导入并写入 `legacy_json_migrated` 标记，解析失败回滚、保留文件可在下次启动重试。
- 所有 SQLite 公共读写经 `spawn_blocking` 在阻塞线程池执行，Mutex 中毒自动恢复；头像缓存写入使用临时文件 + rename 原子替换，仅接受 PNG/JPEG/WebP 扩展名并限制总量 64 MiB（淘汰最旧文件）。
- 时间戳语义统一为**毫秒级 Unix 时间戳**：服务端消息写入使用 `timestamp_millis()`，联系人/群组更新时间戳接口返回毫秒（v3 迁移保证数据库列毫秒精度，资料更新使用 GREATEST 单调推进），模型注释、客户端乐观消息、Flutter 会话时间与消息气泡均按毫秒处理。
- 增量接口使用稳定 keyset 游标：查询参数 `timestamp`（必填）、`after_id`（可选）、`limit`（默认 500，服务端裁剪到 1..=500）。服务端按 `timestamp, id` 排序，条件为 `timestamp > ts OR (timestamp = ts AND id > after_id)`；未传 `after_id` 的旧调用保持 `timestamp > ts` 语义。客户端分别保存 `last_message_ts/id` 与 `last_group_message_ts/id`，每个同步批次在同一个 SQLite 事务中写入消息与更新游标（`Storage::apply_sync_batch`），只有事务成功后才前进游标，并逐条广播 `NewMessage` 事件。
- `SyncService::open_conversation` 按本地最新 `(ts, id)` 循环拉取直到不足一页，再标记本地已读并调用 `POST /message/read` 上报服务端单调游标；本地历史分页通过 `before_ts + before_id` 使用 `(timestamp, message_id)` 稳定翻页（FRB `queryLocalMessages` 参数已同步更新）。
- 服务端 PostgreSQL/MySQL 增量查询与媒体/已读/好友申请/群管理/推送/管理查询均使用运行时 SQL；PostgreSQL 18.7 与 MySQL 8.4 实库均已完成迁移、同毫秒分页、`after_id` 边界、`limit=0` 裁剪、API 与 `live_e2e` 验证。
- 客户端事件通过 `tokio::sync::broadcast` 广播，FRB 侧 `register_event_listener` 转为 `ClientEventDto` 推给 Dart `StreamProvider`；遇到 `Lagged` 时触发 `sync_all` 补偿同步。`UchatClient` 网络操作不再跨全局锁；同步任务使用独立短锁序列化游标推进。
- 消息可靠性：文本与媒体发送先写入 SQLite outbox，文本经 WS（携带回复/提及元数据）、媒体经 `/message/media` REST 补发；文本帧携带客户端 `client_id`，服务端通过 `message_idempotency (sender_id, client_id)` 去重，重复提交返回原消息；服务端成功落库返回 `Ack`，客户端收到后移除 outbox 并广播 `MessageAck`；校验失败返回 `Error` 并广播 `MessageFailed`；断线/重连成功及启动连接后自动补发 outbox。发送失败不会无限重试，错误回执会清理对应队列项并提示。
- 消息回复/提及：长按任意消息回复，`@用户名` 自动识别群成员；服务端仅保留群成员提及并校验回复目标属于同一会话；推送对提及用户加“有人@你”标题前缀，Flutter 气泡高亮并前台提示。
- 消息编辑/撤回通过 WS `EditMessage`/`RecallMessage`，服务端校验发送者身份后更新正文、推进 `updated_at`/`edited_at`/`recalled` 并向会话成员广播 `MessageUpdated`（撤回写入占位文案）；输入状态 `Typing` 仅在会话内临时广播，不落库。客户端同步额外通过 `GET /message/changes?since=<ms>&after_id=&is_group=` 拉取离线期间的编辑/撤回变更，SQLite 保存每类消息的变更游标并在重连补偿中应用。Flutter 聊天页支持长按自己的消息编辑/撤回、正在输入提示及消息更新实时刷新。
- 推送通知：可选 `[push]` 配置启用的持久化推送（PostgreSQL worker 使用租约字段 + `FOR UPDATE SKIP LOCKED` 多实例安全领取，任务年龄/积压暴露为指标）；`provider = "webhook"` 走通用 POST JSON 网关（Bearer token），`provider = "jpush"` 走极光统一推送 REST API（Basic auth、`registration_id`、Android/iOS 通知与业务 extras）。`POST/DELETE /push/token` 管理每用户多设备 token（`push_tokens` 表含 `provider`/`platform`，worker 只取当前 provider 的 token）；消息落库后检测无活跃 WebSocket 的接收者并写入 `push_outbox`，后台 worker 定时轮询、注入 token、投递失败按指数退避重试（最多 5 次；无 token 直接丢弃；成功后删除记录），不阻塞消息主链路。
- 中国环境推送：Android 依赖 Google FCM 不可靠，因此选择极光 JPush 作为统一推送 SDK（单一客户端 SDK，聚合华为/小米/OPPO/vivo/荣耀等厂商通道与 iOS APNs；厂商通道/密钥在极光控制台与各厂商平台配置）。Flutter 端 `services/push_service.dart` 在登录/自动登录后获取 registration_id 并向服务端注册，监听重连刷新 token，退出登录先注销 token 再清会话；结合 `file_selector` 等提供原生能力。Flutter 前台收到非当前会话新消息时仍显示应用内通知。
- 头像缓存下载限制 10s 超时、2 MiB 大小、Content-Type 与魔数校验，拒绝公网 API 下访问内网/回环 URL（允许同主机本地开发），缓存包含当前用户自己的头像。

### 2.6 事件与在线状态

- 用户登录/退出/资料变更时，服务端构造 `Event`（`event_id` 为 Snowflake 风格：42 位毫秒时间戳 + 10 位节点 + 12 位序列，单实例内递增、跨实例通过节点位降低碰撞；`EventKind::LoginIn/LoginOut/UpdateProfile` 独立，时间戳毫秒）并转为 `PublicEvent`（携带 `actor_user_id`）。
- 在线状态事件仅在用户首个会话登录 / 最后一个会话退出时广播；资料变更（用户名/头像）推进好友与同群成员的联系人更新时间戳，确保离线客户端重连后同步到新资料。
- 群加入审批与群公告：`/group/join` 仅提交申请，群主/管理员通过 `/group/join/requests` 查看并 `/group/join/review` 同意/拒绝；`PATCH /group/announcement` 修改群公告并广播资料更新事件；
- `event_broadcast` 按事件类型控制可见范围：登录/登出仅广播给好友，避免向群成员泄露在线状态与 IP 前缀；资料更新广播给好友与同群成员（排除触发者本人）。消息经 `EventBus` 以二进制帧投递：本地 `SenderStore` 维护 `user_id -> session` 索引并按收件人列表批量投递（Redis SessionManager 发送路径不再逐用户 `SMEMBERS`），同时只发布一次到 Redis Pub/Sub 频道 `uchat:ws:broadcast`，其他实例订阅后用本地索引批量投递；普通消息私聊/群聊广播也复用该总线。未启用 redis-support 或配置 URL 为空时退化为仅本机投递。
- 客户端在每次 `sync_all`（登录、重连补偿）时调用 `GET /friend/listv2` 拉取在线状态快照，与本地已记录的在线状态比较后补发 `OnlineStatusChanged`，缓解 Pub/Sub 丢事件导致的在线状态陈旧。
- 群改名会向该群全部成员广播 `UpdateProfile` 事件（`profile_info.group_id`），群成员离线重连则通过群组联系人的 `groups_updated_at` 时间戳同步新群名。
- 设计限制：Redis Pub/Sub 为 fire-and-forget，不提供离线事件重放/至少一次投递；客户端依赖消息 keyset 同步、联系人时间戳、在线状态快照与重连补偿恢复最终一致性，事件 ID 当前不参与客户端去重/断点续传。
- 客户端收到 `LoginIn`/`LoginOut` 时根据 `actor_user_id` 发出 `ClientEvent::OnlineStatusChanged` 与 `ContactsUpdated`；连接状态通过 `ClientEvent::ConnectionStateChanged` 透传。

### 2.7 数据存储层

- **服务端关系库**：`db::DB` 由 `InitDB + UserDB + FriendDB + GroupDB + MessageDB + ManagerDB + PushDB` 组合而成；自 2026-12-31 起仅维护 PostgreSQL，MySQL 实现与迁移冻结在 v1.0.2 状态（新增能力通过 trait 默认方法保持编译兼容）。PostgreSQL 消息实现拆分为 `postgresql/message/{mod,history,idempotency,read,changes,interactions}.rs`。
- **版本化迁移**：`bin/server/migrations/{postgres,mysql}` 包含 v1 基线（表/索引/视图/PostgreSQL 触发器）、v2 增量（群成员 `role`、好友申请、群加入申请与已读游标表）、v3 增量（联系人更新时间戳毫秒精度）、v4（消息 `updated_at`/`edited_at`/`recalled`、`message_idempotency` 与变更索引）、v5（`push_tokens`/`push_outbox`）、v6（`push_tokens.provider`，MySQL v7；MySQL v6 清理旧触发器并改由 DB 实现单调推进联系人/群组时间戳）、v7（回复/提及字段、消息变更/会话索引、`push_outbox` 租约字段/索引、群公告字段；仅 PostgreSQL）、v8（`push_dead_letters` 推送死信表；仅 PostgreSQL）、v9（群禁言字段、`message_reactions`、`message_favorites`、`pinned_messages`、`user_notification_settings`、`conversation_mutes`）、v10（`pg_trgm` GIN 索引与消息归档表）、v11（通知分类开关与静默时段）、v12（`audit_logs` 审计日志）、v13（`friend_request_history` 好友申请历史表）；仅 PostgreSQL；服务端启动自动按 `_uchat_migrations` 顺序应用，空库与旧库均可升级。`tools/init_*.py` 复用同一批迁移文件与记录表。
- **SQLx 离线缓存**：`.sqlx/` 仅含 PostgreSQL 缓存；MySQL 全部查询已改为运行时 `sqlx::query*`，可离线 `cargo check --features mysql`；MySQL 8.4 实库已完成迁移 v1~v7、API 与 `live_e2e` 验证。
- **客户端交互重构与好友申请历史（v1.1.0）**：Flutter 客户端按成熟 IM 信息架构拆分会话/通讯录/统一搜索/好友资料/群资料/群成员/群文件/入群审批/设置等独立页面；新增 `GET /friend/requests/overview` 与 PostgreSQL v13 `friend_request_history` 保留处理历史，好友申请变化通过 WS 事件刷新；`/group/info` 支持非群成员预览群名称/成员人数，`GroupDetailedInfo.member_count` 向后兼容。
- **搜索/归档与通知深化（v1.0.5）**：全局服务端搜索（`/message/search/global` + pg_trgm 索引）、消息导出（`/message/export`）、保留期后台归档（`[archive].retention_days`）；群文件删除、通知分类开关与静默时段、管理员推送死信管理 API、敏感操作审计日志（`/manager/audit-logs`）；E2EE 威胁模型见 ADR-0006（仅设计）。\n- **消息互动与群/多端（v1.0.4）**：消息转发、表情回应（WS 实时广播 + 本地 SQLite v5 缓存）、收藏/置顶、会话内服务端搜索；群文件、成员禁言/全员禁言（管理员豁免）、设备会话列表/远程下线（`/auth/sessions*`）、通知偏好/免打扰/按会话静音（推送入队前抑制）；MinIO/S3 媒体预签名直传（ticket/commit，本地存储回退 multipart）。
- **Session/Cache**：`session-redis` 与 `cache-redis` 默认启用；关闭 feature 时使用内存实现。配置结构体中 `redis.sessions/events/cache` 三个实例字段始终存在；`config.toml.example` 已与配置模型对齐，并新增 `[server].cookie_secure` 与 `[server].session_expire_secs`（有默认值，兼容旧配置）。
- **对象存储与媒体**：`[local].enabled=true` 使用本地文件存储（`/files/{path}` 公开读取，文件写入临时文件 + rename），否则使用 MinIO/S3 并在启动时校验连接/自动建 bucket 与公共读策略；配置 `[minio].base_url` 决定公开 URL 前缀。媒体上传上限 25 MiB，multipart 分块读取并提前拒绝超限，`ObjectStorage::upload` 使用 `bytes::Bytes` 避免 S3 上传前再复制整块数据。上传后尽力生成缩略图（JPEG/PNG 320px，WebP/GIF/视频在安装 ffmpeg 时截取首帧，约定 `uuid_thumb.jpg`）；后台任务每 6 小时清理超过 24 小时且未被消息引用的 `media/` 对象；客户端流式分块上传并上报进度、支持取消。
- **推送队列**：PostgreSQL `push_outbox` 使用租约字段 + `FOR UPDATE SKIP LOCKED` 多实例领取；达到最大重试或负载无法解析的条目在事务内移入 `push_dead_letters`（迁移 v8）并上报 `uchat_push_dead_letter_total`。
- **启动与可观测性**：所有初始化错误返回 `anyhow::Result` 并由 `main` 记录后非零退出，不再 panic；启动支持 SIGINT/SIGTERM 优雅关闭；`/healthz`、`/readyz`、请求 ID/耗时日志与管理审计日志已落地；内部管理监听新增 `GET /metrics`（Prometheus 文本格式：HTTP 计数/延迟直方图、WS 连接/帧、消息计数、广播耗时/收件人数、推送队列/成功失败/死信、媒体上传/缩略图/清理统计），`x-request-id` 支持上游透传并贯穿响应头/日志。内存 SessionManager 支持过期清理。

## 2.8 日志与诊断

- **共享 `crate/uchat_logging`**：服务端、管理服务与 Flutter 桥接共用同一 `log` 实现。生产者打印一行后非阻塞入有界队列，后台 writer 线程批量写入 `<dir>/<app>.log`；队列满时丢日志并记录 dropped 计数，不阻塞请求/UI 线程。
- **轮转与保留**：按 `max_file_bytes` 轮转，保留 `max_files` 个文件并清理超过 `max_age_days` 的轮转文件；`uchat_logging` 默认 5 MiB/5 份/7 天，队列 2048，可通过配置或环境变量调整。
- **配置来源**：服务端使用 `config.toml` 的 `[log]`（`level`/`dir`/`console`/`max_file_bytes`/`max_files`/`max_age_days`/`queue_capacity`）；`UCHAT_LOG_LEVEL`、`UCHAT_LOG_DIR`、`UCHAT_LOG_CONSOLE`、`UCHAT_LOG_MAX_BYTES`、`UCHAT_LOG_MAX_FILES`、`UCHAT_LOG_MAX_AGE_DAYS`、`UCHAT_LOG_QUEUE_CAPACITY` 可覆盖（`RUST_LOG` 作为级别回退，兼容既有部署脚本）。管理服务默认 `logs/uchat-admin.log`，容器镜像使用 `/var/log/uchat`。
- **Flutter 前端**：FRB 在 `init_client`/`reset_client` 时初始化 `<data_dir>/logs/uchat.log`，暴露 `log_message`、`diagnostics_log_path`、`diagnostics_log_tail`；Dart `LogService` 转发 UI/Flutter 错误并在个人页“诊断日志”展示路径与已脱敏日志尾部（`UCHAT_LOG_DIR` 可覆盖目录）。日志尾部读取会脱敏 `Authorization`、常见 `*token/*secret/*password` 赋值与私钥块。
- **Panic 与退出**：初始化时安装 panic hook；服务端与管理服务收到 SIGINT/SIGTERM 优雅关闭后调用 `uchat_logging::shutdown()` 刷盘并 join writer 线程。

## 2.9 发布与部署

- **服务端**：`uchat-server` + `uchat-admin` 以 Linux systemd 部署为主：`packaging/server/build-tarball.sh` 生成便携 tarball（含 `config.toml.example`、systemd 单元、`install-server.sh`），`build-deb.sh` 生成 `.deb`（postinst 创建用户/目录/配置模板，purge 清理）；`deploy/install-server.sh` 支持 curl 一键下载、SHA256 校验、`--config/--enable/--uninstall/--purge`。Dockerfile 继续支持容器部署。
- **客户端**：Linux 通过 `packaging/linux/` 生成 tarball、AppImage、`.deb`；Windows 通过 `flutter/uchat_app/windows` runner 与 `packaging/windows/build-windows.ps1` 生成 portable zip、7-Zip SFX 单文件便携 exe、Inno Setup 安装版；Android 通过 cargokit 构建 Rust/NDK 动态库并由 `packaging/android/collect-apks.sh` 校验并收集 split-per-abi APK。
- **工具链**：`flutter/uchat_app/rust_builder` 使用 cargokit 在 Flutter 构建中自动编译 `uchat_app_native`；FRB 2.13 在虚拟 workspace 下的 loader stem 退化由 `tools/fix_frb_loader.py --fix` 修正并在 CI 校验。`.github/workflows/release.yml` 在 `v*` tag 触发质量门禁、多平台构建、资产校验、`SHA256SUMS` 与 draft GitHub Release。详见 [deployment.md](deployment.md) 与 [release-process.md](release-process.md)。

## 3. 模块职责与目录

```text
.
├── admin/                      # 独立 Web 管理面板静态资源（原生 HTML/CSS/JS，由 uchat-admin 内嵌）
├── bin/
│   ├── server/                 # 主服务端（axum：公网 API + 内部管理 API 监听）
│   └── admin/                  # 独立管理面板服务 uchat-admin（静态面板 + 同源 API 代理）
├── crate/
│   ├── uchat_model/            # 共享数据模型、REST DTO、二进制帧、事件
│   └── uchat_logging/          # 共享异步轮转日志/诊断脱敏
├── lib/
│   └── uchat_client/           # Rust 客户端核心（HTTP/WS/同步/SQLite）
├── flutter/
│   └── uchat_app/              # Flutter 应用 + FRB Rust bridge（根 workspace 成员）
├── docs/                       # 工程文档（本目录）
│   ├── api/                    # OpenAPI 生成文档
│   ├── adr/                    # 架构决策记录
│   └── ...
├── deploy/                     # 服务端 curl 安装/卸载脚本
├── packaging/                  # 服务端 deb/tarball、客户端 Linux/Windows/Android 打包
├── tools/                      # 数据库初始化、OpenAPI、版本/发布资产与 E2E 脚本
├── .sqlx/                      # SQLx 离线查询缓存（当前仅 PostgreSQL）
├── Cargo.toml / Cargo.lock     # 根 workspace（含 Flutter bridge，单锁文件）
├── clippy.toml / .editorconfig / .gitattributes / .cargo/audit.toml
├── config.toml.example         # 配置模板（已与 config/model.rs 对齐）
├── .env.example                # 环境变量模板（.env 不再跟踪）
├── README.md / CONTRIBUTING.md / CHANGELOG.md / LICENSE
```

Flutter 端目录职责：

- `lib/screens/`：页面级 UI 与交互，当前包含 `login_screen`、`main_shell`、`chats_tab`、`contacts_tab`、`profile_tab`、`chat_screen`、`server_settings_sheet`。
- `lib/providers/app_providers.dart`：Riverpod 状态入口（`settingsServiceProvider`、`chatRepositoryProvider`、`serverUrlProvider`、`clientStateProvider`、`conversationsProvider`、`contactsProvider`、`eventStreamProvider`）。
- `lib/repositories/chat_repository.dart`：包装 FRB 生成 API，处理本地数据目录与事件消息解析。
- `lib/services/settings_service.dart`：`shared_preferences` 保存服务器地址（默认 `http://127.0.0.1:25597`，与服务端默认端口一致）。
- `lib/services/push_service.dart`：极光 JPush 推送注册/刷新/注销。
- `lib/services/log_service.dart`：将 Flutter 侧日志/错误转发到共享 Rust 日志，并读取脱敏诊断尾部。
- `lib/src/rust/api/**` 与 `lib/src/rust/api/frb_generated*.dart`、`rust/src/frb_generated.rs`：`flutter_rust_bridge` 生成文件，禁止手改。

## 4. 当前约束与已知风险

下列问题在 [iteration-plan.md](iteration-plan.md) 中均有编号、证据、目标与验收标准：

| 领域 | 当前状态 | 待办/问题编号 |
|------|----------|---------------|
| 实时消息 | 已统一二进制帧（v3 ACK/Error/编辑撤回/Typing）并加固解码边界；单元测试与 PostgreSQL/MySQL 双库 live E2E（幂等/变更补偿/推送）通过；剩余 WS handler 级单测与显式能力协商 | ISSUE-001（待验收） |
| 管理后台 | 管理 API 仅挂内部管理监听（默认 `127.0.0.1:25598`），公网端口不暴露 `/manager`/`/admin`；独立 `uchat-admin`（默认 25600）提供 `/admin/` 并同源代理管理 API，带 Origin/CSRF 校验、安全头与可信代理链；真实 Chrome CDP 浏览器 E2E 已通过 | ISSUE-002（待验收） |
| 配置与密钥 | 配置 Debug 已脱敏、示例模板对齐、新增配置解析/脱敏测试；日志中密码/session 已脱敏 | ISSUE-003（待验收） |
| 认证安全 | bcrypt cost 12 + 登录透明升级、256-bit 随机令牌、Cookie 属性/退出清除、按 IP/Redis 共享登录限速、统一认证错误；客户端 AES-256-GCM 会话文件与旧 SQLite 迁移；HTTPS/TLS 部署说明与隔离 E2E 待补 | ISSUE-004（待验收） |
| 同步一致性 | 毫秒单位统一、`(timestamp, after_id)` keyset 游标、limit 1..=500、事务内消息+游标、SQLite 复合主键迁移与本地分页 tie-breaker；PostgreSQL/MySQL 双库 live E2E 与编译/迁移验证通过；消息编辑撤回通过 `/message/changes` 离线补偿 | ISSUE-005（待验收） |
| 服务端并发 | 已移除全局 `Arc<Mutex<Request/Manager>>`，bcrypt 迁移到阻塞线程池，请求可并发 | ISSUE-006（待验收） |
| 输入/授权 | 群成员授权、消息/用户名/密码/群名/头像限制、魔数校验、安全文件名与错误脱敏已落地 | ISSUE-007（待验收） |
| 客户端存储 | `user_version` 迁移、一次性 JSON 导入、`spawn_blocking`、头像安全/大小/缓存限制已落地 | ISSUE-008（待验收） |
| 客户端生命周期 | 自动登录、wss/TLS、退避重连、连接状态事件、任务清理、Lagged 补偿同步已落地 | ISSUE-009（待验收） |
| 数据库 | 版本化迁移 PostgreSQL v1~v6 / MySQL v1~v7、运行时 SQL 双后端、初始化脚本复用迁移；PostgreSQL 18.7 与 MySQL 8.4 实库迁移/集成均已验证 | ISSUE-010（待验收） |
| 工程保障 | 统一根 workspace（单锁文件）、共享 `uchat_logging`、server lib/bin 拆分、CI `--locked`/clippy/doc/OpenAPI diff、版本一致性、FRB 2.13 codegen 与工具链 latest stable 已落地 | ISSUE-011（待验收） |
| 仓库/文档 | 根 `VERSION` 单一版本来源与校验脚本、OpenAPI 预生成文档（含 push token）已同步 | ISSUE-012（待验收） |
| 运维可观测性 | 主服务 `/healthz`/`/readyz`、请求/审计日志、优雅关闭、本地存储后端、Compose 与 Dockerfile 已落地 | ISSUE-013（待验收） |
| Flutter 体验 | 默认端口、自动登录、社交/群管理/媒体/编辑撤回/输入状态/错误反馈、i18n、`material_ui`、原生文件选择器与关键路径 widget 测试已落地 | ISSUE-014（待验收） |

> 说明：架构文档只描述当前实现与风险，不把计划中的目标写成已完成。标记“待验收”表示代码与本地单元测试已落地，但仍需完整门禁、Flutter/数据库集成或环境验证；实现变化后需同步修订本文件与相关 ADR。
