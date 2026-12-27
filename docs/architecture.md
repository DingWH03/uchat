# Uchat 架构说明

本文描述当前仓库的代码结构、核心数据流、模块边界与已知风险。内容以当前实现为准，随代码同步维护；问题清单与后续计划见 [iteration-plan.md](iteration-plan.md)，开发与验证流程见 [development.md](development.md)，关键决策见 [adr/README.md](adr/README.md)。

## 1. 总体分层

```text
┌──────────────────────────────────────────────────────────────┐
│ Flutter UI  (flutter/uchat_app/lib)                          │
│  screens/      登录、主框架、会话/通讯录/我的、聊天页         │
│  providers/    Riverpod 状态与事件订阅                        │
│  repositories/ 对 FRB API 的封装                              │
│  services/     本地设置（shared_preferences）                 │
│  widgets/      通用组件（Toast、头像、消息气泡等）            │
│  src/rust/     FRB 生成的 Dart 绑定（不要手改）               │
└───────────────────────────┬──────────────────────────────────┘
                            │ flutter_rust_bridge 2.11.1
┌───────────────────────────▼──────────────────────────────────┐
│ Rust Bridge  (flutter/uchat_app/rust)                        │
│  src/api.rs       全局客户端句柄、DTO、事件流注册             │
│  src/frb_generated.rs  生成代码（不要手改）                   │
│  独立 Cargo workspace（有自己的 Cargo.lock）                  │
└───────────────────────────┬──────────────────────────────────┘
                            │ path dependency
┌───────────────────────────▼──────────────────────────────────┐
│ Rust 核心库  (lib/uchat_client)                              │
│  api/     HTTP REST 客户端、Cookie Jar                        │
│  ws/      WebSocket 连接、心跳、读写循环与消息分发            │
│  event/   ClientEvent 事件模型                                │
│  sync/    增量同步、会话打开、头像缓存                        │
│  state/   AppState 快照                                       │
│  storage/ SQLite 本地缓存与旧 JSON 迁移                       │
└───────────────────────────┬──────────────────────────────────┘
                            │ 共享契约
┌───────────────────────────▼──────────────────────────────────┐
│ 共享模型  (crate/uchat_model)                                │
│  model / request / manager / message / frame / event         │
│  REST DTO（serde/utoipa）+ WebSocket 自定义二进制帧/事件模型  │
└───────────────────────────┬──────────────────────────────────┘
                            │ 服务端依赖
┌───────────────────────────▼──────────────────────────────────┐
│ 服务端  (bin/server, axum)                                   │
│  server/route     公网 API 与内部管理路由按监听器分离          │
│  api/handler/     HTTP/WS 提取器、鉴权包装与响应转换          │
│  api/request/     普通业务编排（用户/好友/群组/消息/会话）    │
│  api/manager/     管理后台业务编排                            │
│  db/              MySQL / PostgreSQL 双实现（trait 抽象）     │
│  session/         SessionManager：内存或 Redis                │
│  cache/           CacheManager：内存或 Redis                  │
│  storage/         S3/MinIO 兼容对象存储（当前 MinioStorage）  │
│  监听器1：公网 API（25597）；监听器2：内部管理 API（25598）   │
└───────────────┬───────────────────────┬──────────────────────┘
                │                       │
        PostgreSQL / MySQL          Redis / S3(MinIO/Silo)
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

- 根 `Cargo.toml` workspace 成员为 `bin/server`、`bin/admin`、`lib/uchat_client`、`crate/uchat_model`；`admin/` 是独立 Web 管理面板静态模块（原生 HTML/CSS/JS，无 Node 构建链），由 `uchat-admin` 内嵌并通过 `/admin/` 提供。
- 主服务拆分为两个监听地址：`[server].address` 公网 API 不挂载 `/manager/**` 与 `/admin/**`；`[admin].address` 内部管理监听（默认 `127.0.0.1:25598`，可通过 `[admin].enabled=false` 关闭）只供 `uchat-admin` 访问。
- 已清理历史遗留：`bin/client`（未加入 workspace 的旧客户端）、`lib/uchat_client/src/ffi`（重复 FFI 封装）、未使用的 `flutter_rust_bridge` 依赖、空 `event_manager` 目录与未使用的状态模型文件均已移除。
- `flutter/uchat_app/rust` 是独立 workspace，通过 path 依赖引用根 crate，以便 `flutter_rust_bridge` 插件独立构建；因此仓库内存在根 `Cargo.lock` 与 `flutter/uchat_app/rust/Cargo.lock` 两份锁文件，依赖变更时需要分别确认。
- 共享模型 crate 通过 `feature = "mysql"` / `feature = "postgres"` 条件编译数据库类型映射；客户端构建时不启用数据库 feature（`sqlx::Type` 等属性需条件编译，见 `crate/uchat_model/src/model.rs`）。

## 2. 核心数据流

### 2.1 登录与会话

```mermaid
sequenceDiagram
    participant UI as Flutter UI
    participant Bridge as FRB Bridge
    participant Client as uchat_client
    participant Server as uchat-server
    participant DB as PostgreSQL/MySQL

    UI->>Bridge: login(userid, password)
    Bridge->>Client: UchatClient::login
    Client->>Server: POST /auth/login
    Server->>DB: 查询密码哈希与角色
    Server->>Server: bcrypt 校验 + 创建 session
    Server-->>Client: JSON data=session_id + Set-Cookie HttpOnly
    Client->>Server: GET /user/me（携带 Cookie）
    Client->>Client: 写入 AppState + SQLite sessions 表
    Client->>Server: 触发 SyncService::sync_all
    Bridge-->>UI: session_id
```

- 服务端会话由 `SessionManagerTrait` 管理：默认 feature 使用 Redis（`session-redis`），关闭后可使用内存实现；会话默认过期时间 2 小时（可由 `[server].session_expire_secs` 配置，Redis 分支滑动刷新）。
- 登录成功时密码校验使用 bcrypt（`BCRYPT_COST = 12`，旧低成本哈希在登录成功后透明重哈希）；会话令牌改为 256-bit 随机性（两个 UUID v4 拼接为 64 位十六进制字符串，见 `server/src/security.rs`）。
- 登录 Cookie 通过 `session_cookie_header` 统一生成：`Path=/; HttpOnly; SameSite=Lax; Max-Age=<session_expire_secs>`，`[server].cookie_secure = true` 时附加 `Secure`；退出登录成功时下发 `Max-Age=0` 清除 Cookie。
- 登录按 IP 做内存滑动窗口失败限速（默认 5 分钟内最多 10 次失败，超限返回 429）；对“用户不存在”和“密码错误”统一返回认证失败，认证相关数据库内部错误不再回传客户端；日志中的 session 标识使用不可逆指纹（`session_fingerprint`）。
- 客户端 `ApiClient` 使用 `reqwest::cookie::Jar` 保存 `session_id`，登录成功时同时依赖 Set-Cookie 和本地兜底写入 Cookie；WebSocket 握手通过 Cookie 头携带 `session_id`。
- 当前客户端启动时固定进入登录页，尚未使用 SQLite 中保存的历史 session 自动恢复登录；登录请求日志已移除密码字段。

### 2.2 HTTP REST 请求（普通用户接口）

```mermaid
flowchart LR
    UI["Flutter UI / providers"] --> Repo["ChatRepository"]
    Repo --> Bridge["FRB api.rs"]
    Bridge --> Client["UchatClient / ApiClient"]
    Client --> Route["axum route"]
    Route --> Handler["api/handler/request/**"]
    Handler --> Auth["auth_with_session（读取 Cookie + 查 session）"]
    Auth --> Req["Arc<Mutex<Request>>"]
    Req --> DB["DB trait（MySQL/PostgreSQL）"]
    Req --> Cache["CacheManager（内存/Redis）"]
    Req --> Storage["MinIO ObjectStorage"]
    Req --> Resp["RequestResponse<T>"]
```

- 路由按 `/auth`、`/user`、`/friend`、`/group`、`/message` 分组挂载在公网监听器；`/manager/**` 与管理用 `/auth/*` 只挂载在内部管理监听器（见 `bin/server/src/server/route/` 的 `public_router` / `admin_router`）。
- 普通接口通过 `auth_with_session` 包装认证：从 Cookie 读取 `session_id`，调用 `SessionManagerTrait::check_session` 取得用户 ID，再把 `Arc<Mutex<Request>>` 与用户 ID 交给业务闭包。
- 响应统一包装为 `RequestResponse<T> { status, code, message, data }`，其 `IntoResponse` 同时把 `code` 映射为 HTTP 状态码；认证与分页接口已改为脱敏错误提示，其余普通接口仍存在透传内部错误字符串的情况（`ISSUE-007` 继续清理）。
- 服务端 `AppState` 只有两个全局锁：`request: Arc<Mutex<Request>>` 与 `manager: Arc<Mutex<Manager>>`。handler 在业务闭包内再次 `lock().await`，并在持有锁期间执行数据库/缓存/对象存储等异步调用（`ISSUE-006`）。

### 2.3 管理后台接口与管理面板

- 管理 API（`/manager/**`）不挂载在公网 API 端口，只挂载在主服务的**内部管理监听器**（`[admin].address`，默认 `127.0.0.1:25598`）；`[admin].enabled=false` 可禁用。`/manager/**` 下所有 handler 读取 Cookie 并通过 `SessionManagerTrait::check_session_role` 检查 `RoleType::Admin`；未登录 401，非管理员 403。
- `GET /manager`（兼容 `/manager/`）的 `handle_admin_dashboard` 为**只读概览**：必须管理员会话访问；不再接受 `clear_all` / `remove_user` 等写操作 query；页面不输出原始 `session_id`（仅显示会话序号、IP、创建时间）。HTML 渲染有单元测试确保不泄露 session_id 与操作表单（`ISSUE-002`）。
- **独立管理服务 `bin/admin`（`uchat-admin`）**：axum 服务，默认监听 `127.0.0.1:25600`（`UCHAT_ADMIN_LISTEN`），上游 `http://127.0.0.1:25598`（`UCHAT_ADMIN_UPSTREAM`）。它内嵌 `admin/` 静态面板并通过 `/admin/`（及 `/admin/app.js`、`/admin/style.css`）提供；根路径 `/` 重定向到 `/admin/`；`/healthz` 返回健康文本。
- **同源代理与安全**：`uchat-admin` 仅代理白名单路径 `/auth/login`、`/auth/logout`、`/auth/check_session`、`/manager` 与 `/manager/**`；对 POST/DELETE 等状态变更校验 `Origin`/`Referer` 与请求 `Host` 同源；所有响应附加 CSP、`X-Content-Type-Options`、`X-Frame-Options`、`Referrer-Policy` 安全头；代理覆盖写 `X-Forwarded-For` 为连接对端地址，主服务仅在内部管理监听器中间件中信任该头（用于 session IP 与登录限速）。面板不直接连接 DB/Redis/S3。
- 面板支持管理员登录、概览统计、在线用户/会话管理、用户列表/详情/角色调整/删除、好友关系查看/删除、近期私聊消息查看/删除；说明见 [admin/README.md](../admin/README.md)，决策见 [ADR-0003](adr/0003-admin-panel-service.md)。
- 当前管理 API 仍由各 handler 重复校验 Cookie/管理员角色，尚未抽成统一鉴权中间件；后续可继续统一，并补充面板代理/安全头的自动化集成测试（`ISSUE-002`）。

### 2.4 WebSocket 实时通道与协议

按 [ADR-0002](adr/0002-websocket-protocol.md) 拍板结果，WebSocket 数据通道统一采用自定义二进制帧，REST 继续使用 JSON：

- 帧头固定 11 字节：

  ```text
  [ magic(2)="IM" | version(1)=1 | dir(1) | kind(1) | flags(2) | payload_len(4) | payload... ]
  ```

- `ClientMessage`（C2S）、`ServerMessage`（S2C）实现 `FrameCodec`；`PublicEvent` 在 `ServerMessage::Event` 内使用独立二进制内容编码。
- 编解码边界：`MAX_FRAME_PAYLOAD = 1 MiB`、`MAX_MESSAGE_BYTES = 16 KiB`、事件内容/字符串长度上限；拒绝截断帧、尾随字节、错误方向/kind、非法 UTF-8 与超限声明，长度校验发生在分配前。
- 服务端 `ws/mod.rs` 只处理 `Message::Binary` 并调用 `ClientMessage::from_frame`；收到 `Message::Text` 时记录告警并关闭连接。服务端私聊/群聊消息与 `event_broadcast` 统一用 `ServerMessage::to_frame()` 生成 `Message::Binary` 广播。
- 客户端 `ws/mod.rs` 发送 `ClientMessage::to_frame()` 二进制帧，只处理 `Message::Binary` 并调用 `ServerMessage::from_frame`；发送前校验消息长度不超过 `MAX_MESSAGE_BYTES`；收到 `Message::Text` 记录告警。
- 协议编解码与边界已有单元测试（`crate/uchat_model/tests/protocol.rs`）；真实双客户端端到端测试已通过（`UCHAT_LIVE_URL` 门控的 `lib/uchat_client/tests/live_e2e.rs`，覆盖私聊/群聊/事件/毫秒时间戳/keyset 游标）。剩余改进：显式的协议版本/能力协商、消息 ACK/错误回执、WS handler 级不依赖数据库的测试（`ISSUE-001` 保持待验收，不把缺失项标为完成）。
- 连接生命周期（自动重连、心跳失败状态、发送队列等）仍由 `ISSUE-009` 跟踪。

### 2.5 客户端增量同步与本地缓存

```mermaid
flowchart LR
    Login["登录成功 / connect_ws / 手动同步"] --> Sync["SyncService::sync_all"]
    Sync --> Contacts["sync_contacts：按更新时间戳拉取联系人"]
    Contacts --> SQLiteC["SQLite users/groups + sync_meta"]
    Sync --> Msgs["sync_messages：按 (timestamp, after_id) 游标分页拉取"]
    Msgs --> API["GET /message/*/after?timestamp=&after_id=&limit="]
    API --> SQLiteM["SQLite messages/conversations"]
    Sync --> Avatars["cache_avatars：逐个下载头像文件"]
    Avatars --> Files["data_dir/avatars/*"]
    SQLiteM --> Events["ClientEvent::NewMessage / ContactsUpdated / SyncCompleted"]
    Events --> FRB["register_event_listener StreamSink"]
    FRB --> Riverpod["providers 刷新会话/通讯录"]
```

- 本地 SQLite 表：`sync_meta`、`users`、`groups`、`conversations`、`messages`、`sessions`；头像文件保存在应用数据目录 `avatars/`。`messages` 主键为 `(is_group, message_id)`（私聊/群聊各自序列的 message_id 不会互相覆盖），旧单列主键库在启动时自动迁移并保留数据。
- `Storage::new` 建表后会扫描旧数据目录中的 `contacts.json`、`msg_u_*.json`、`msg_g_*.json` 并导入 SQLite（当前每次启动都会重复扫描，尚未记录迁移标记，归入 `ISSUE-008`）。
- 时间戳语义统一为**毫秒级 Unix 时间戳**：服务端消息写入使用 `timestamp_millis()`，模型注释、客户端乐观消息、Flutter 会话时间与消息气泡均按毫秒处理。
- 增量接口使用稳定 keyset 游标：查询参数 `timestamp`（必填）、`after_id`（可选）、`limit`（默认 500，服务端裁剪到 1..=500）。服务端按 `timestamp, id` 排序，条件为 `timestamp > ts OR (timestamp = ts AND id > after_id)`；未传 `after_id` 的旧调用保持 `timestamp > ts` 语义。客户端分别保存 `last_message_ts/id` 与 `last_group_message_ts/id`，每个同步批次在同一个 SQLite 事务中写入消息与更新游标（`Storage::apply_sync_batch`），只有事务成功后才前进游标，并逐条广播 `NewMessage` 事件。
- `SyncService::open_conversation` 按本地最新 `(ts, id)` 循环拉取直到不足一页，再标记已读；本地历史分页通过 `before_ts + before_id` 使用 `(timestamp, message_id)` 稳定翻页（FRB `queryLocalMessages` 参数已同步更新）。
- 服务端 PostgreSQL/MySQL 增量查询改为运行时 `query_as`（不依赖 `.sqlx` 查询宏），并补充了 `timestamp, id` 组合索引脚本；已在本地 PostgreSQL 实测同毫秒多条消息分页、 `after_id` 边界与 `limit=0` 裁剪；MySQL 的编译与执行验证仍待补（`ISSUE-010`）。
- 客户端事件通过 `tokio::sync::broadcast` 广播，FRB 侧 `register_event_listener` 将 `ClientEvent` 转为 `ClientEventDto` 推给 Dart `StreamProvider`；广播容量 256，落后时会丢弃并继续（`ISSUE-009`）。
- 仍待改进：`sync_all` 在登录/连接期间仍可能持有客户端状态锁并顺序下载头像；SQLite 同步访问、schema 版本化与头像缓存安全见 `ISSUE-008`/`ISSUE-009`。

### 2.6 事件与在线状态

- 用户登录/退出时，`api/request/user.rs` 构造 `Event` 并调用 `event_broadcast`；事件通过好友列表缓存 `get_friends_ids` 找到好友，再以二进制帧广播 `ServerMessage::Event(PublicEvent)`。
- `Event.event_id` 目前固定为 `0`，`EventKind` 与事件内容存在不完全对应（如 `LoginOut` 仍使用 `LoginIn`，事件模型待扩展）；事件仅面向好友，群组/资料更新广播范围尚未完善。
- 客户端 `handle_public_event` 会把 `LoginIn`/`LoginOut`/`UpdateProfile` 转为 `ClientEvent::ContactsUpdated`，但没有实际发放 `OnlineStatusChanged`（后续可结合在线状态查询或事件载荷实现）。
- 事件广播目前依赖单实例内存中的会话/连接（原空 `event_manager` 占位模块已清理）；多实例部署前需接入跨实例消息总线。

### 2.7 数据存储层

- **服务端关系库**：`db::DB` 由 `InitDB + UserDB + FriendDB + GroupDB + MessageDB + ManagerDB` 组合而成；MySQL 与 PostgreSQL 各自实现同一 trait，SQL 与结构映射存在重复维护。
- **SQLx 离线缓存**：仓库 `.sqlx/` 目录目前包含 40 个 PostgreSQL 查询缓存（无 MySQL 条目）。`tools/README.md` 给出的 `cargo sqlx prepare` 命令也只针对 PostgreSQL；启用 `mysql` feature 时无法仅依靠现有 `.sqlx` 离线构建。消息增量查询已改为运行时查询，其余查询仍使用 `query!` 宏；MySQL 编译/集成验证待 `ISSUE-010`/基础设施。
- **初始化脚本**：`tools/init_postgresql.py` / `tools/init_mysql.py` 直接执行建表、索引、视图和触发器脚本，没有版本化迁移表/schema 版本校验；本轮已补充 `(timestamp, id)` 等组合索引（仅新库脚本生效，已有库需迁移）。
- **Session/Cache**：`session-redis` 与 `cache-redis` 默认启用；关闭 feature 时使用内存实现。配置结构体中 `redis.sessions/events/cache` 三个实例字段始终存在；`config.toml.example` 已与配置模型对齐，并新增 `[server].cookie_secure` 与 `[server].session_expire_secs`（有默认值，兼容旧配置）。
- **对象存储**：`StorageBackend::Minio` 在启动时硬编码启用并执行 `test_connection()`，MinIO 不可用会导致服务启动失败；本地存储实现只有注释占位（`ISSUE-013`）。
- **启动失败处理**：数据库/Redis/MinIO 初始化失败时服务端多处仍 `panic!`；`main` 中配置加载失败或 `start()` 返回错误时已改为记录错误并以非零退出码退出；就绪检查、优雅关闭与把 panic 改为可读错误归入 `ISSUE-013`。

## 3. 模块职责与目录

```text
.
├── admin/                      # 独立 Web 管理面板静态资源（原生 HTML/CSS/JS，由 uchat-admin 内嵌）
├── bin/
│   ├── server/                 # 主服务端（axum：公网 API + 内部管理 API 监听）
│   └── admin/                  # 独立管理面板服务 uchat-admin（静态面板 + 同源 API 代理）
├── crate/
│   └── uchat_model/            # 共享数据模型、REST DTO、二进制帧、事件
├── lib/
│   └── uchat_client/           # Rust 客户端核心（HTTP/WS/同步/SQLite）
├── flutter/
│   └── uchat_app/              # Flutter 应用 + FRB Rust bridge
├── docs/                       # 工程文档（本目录）
│   ├── api/                    # OpenAPI 生成文档
│   ├── adr/                    # 架构决策记录
│   └── ...
├── tools/                      # 数据库初始化、OpenAPI 转 Markdown 脚本
├── .sqlx/                      # SQLx 离线查询缓存（当前仅 PostgreSQL）
├── Cargo.toml / Cargo.lock     # 根 workspace
├── config.toml.example         # 配置模板（已与 config/model.rs 对齐）
├── .env.example                # 环境变量模板（.env 不再跟踪）
├── README.md / CONTRIBUTING.md / CHANGELOG.md / LICENSE
```

Flutter 端目录职责：

- `lib/screens/`：页面级 UI 与交互，当前包含 `login_screen`、`main_shell`、`chats_tab`、`contacts_tab`、`profile_tab`、`chat_screen`、`server_settings_sheet`。
- `lib/providers/app_providers.dart`：Riverpod 状态入口（`settingsServiceProvider`、`chatRepositoryProvider`、`serverUrlProvider`、`clientStateProvider`、`conversationsProvider`、`contactsProvider`、`eventStreamProvider`）。
- `lib/repositories/chat_repository.dart`：包装 FRB 生成 API，处理本地数据目录与事件消息解析。
- `lib/services/settings_service.dart`：`shared_preferences` 保存服务器地址（默认 `http://127.0.0.1:8080`，与服务端默认端口 `25597` 不一致，见 `ISSUE-014`）。
- `lib/src/rust/api/**` 与 `lib/src/rust/api/frb_generated*.dart`、`rust/src/frb_generated.rs`：`flutter_rust_bridge` 生成文件，禁止手改。

## 4. 当前约束与已知风险

下列问题在 [iteration-plan.md](iteration-plan.md) 中均有编号、证据、目标与验收标准：

| 领域 | 当前状态 | 待办/问题编号 |
|------|----------|---------------|
| 实时消息 | 已统一二进制帧并加固解码边界；单元测试与本地双客户端 live E2E（私聊/群聊/事件）通过；待 WS handler 级单元测试与显式版本协商/ACK | ISSUE-001（待验收） |
| 管理后台 | 管理 API 仅挂内部管理监听（默认 `127.0.0.1:25598`），公网端口不暴露 `/manager`/`/admin`；独立 `uchat-admin`（默认 25600）提供 `/admin/` 并同源代理管理 API，带 Origin/CSRF 校验、安全头与 XFF 覆盖；面板功能已拆分完成，待自动化代理/浏览器 E2E 覆盖 | ISSUE-002（待验收） |
| 配置与密钥 | 配置 Debug 已脱敏、示例模板对齐、新增配置解析/脱敏测试；日志中密码/session 已脱敏 | ISSUE-003（待验收） |
| 认证安全 | bcrypt cost 12 + 登录透明升级、256-bit 随机令牌、Cookie 属性/退出清除、按 IP 登录限速、统一认证错误；本地实测限速 429、Cookie 属性/清除与统一 401；客户端安全存储、HTTPS/TLS 与旧哈希重哈希 E2E 待做 | ISSUE-004（待验收） |
| 同步一致性 | 毫秒单位统一、`(timestamp, after_id)` keyset 游标、limit 1..=500、事务内消息+游标、SQLite 复合主键迁移与本地分页 tie-breaker；本地 PostgreSQL 同毫秒分页/limit 裁剪与 Flutter analyze/test 验证通过；MySQL 验证待做 | ISSUE-005（待验收） |
| 服务端并发 | 全局 `Arc<Mutex<Request/Manager>>` 覆盖 DB/Redis 调用，串行化请求 | ISSUE-006 |
| 输入/授权 | 群消息读取/发送缺少成员校验；消息/用户名/头像大小与内容校验、上传路径清理、统一错误脱敏仍待补 | ISSUE-007 |
| 客户端存储 | SQLite 无 `user_version` 版本迁移；同步 Mutex 阻塞；JSON 迁移每次启动重复；头像下载无上限/安全校验 | ISSUE-008 |
| 客户端生命周期 | WS 无自动重连/连接状态；旧连接/监听任务未取消；未实现自动登录；事件广播落后丢弃 | ISSUE-009 |
| 数据库 | 双数据库 SQL 重复维护；仅 PostgreSQL SQLx 缓存；无版本化迁移；现有库索引升级路径未建 | ISSUE-010 |
| 工程保障 | 已新增 Rust 单测（协议/配置/安全/授权/存储/同步/管理服务代理边界）；仍无 CI/工具链固定，fmt/clippy 未过，swagger 下载依赖外网，Flutter 检查依赖容器网络 | ISSUE-011 |
| 仓库/文档 | 已移除 `bin/client`、重复 FFI 模块、未用依赖与空模块；版本号多源、OpenAPI 预生成文档未同步仍待处理 | ISSUE-012（进行中） |
| 运维可观测性 | 管理服务提供 `/healthz`；主服务仍无完整 health/ready、结构化日志、优雅关闭；MinIO/Redis 强依赖启动；无本地 compose | ISSUE-013 |
| Flutter 体验 | 中文硬编码无 i18n、默认服务器端口仍为 8080、资料/密码修改错误处理不足、缺少头像上传/群成员选择等 | ISSUE-014 |

> 说明：架构文档只描述当前实现与风险，不把计划中的目标写成已完成。标记“待验收”表示代码与本地单元测试已落地，但仍需完整门禁、Flutter/数据库集成或环境验证；实现变化后需同步修订本文件与相关 ADR。
