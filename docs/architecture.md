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
│  widgets/      通用组件（Toast、头像、消息气泡等）             │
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
│  ffi/     旧式 FFI 封装（当前 Flutter 桥未直接使用）          │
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
│  server/route     路由与 AppState（Request/Manager 全局锁）   │
│  api/handler/     HTTP/WS 提取器、鉴权包装与响应转换          │
│  api/request/     普通业务编排（用户/好友/群组/消息/会话）    │
│  api/manager/     管理后台业务编排                            │
│  db/              MySQL / PostgreSQL 双实现（trait 抽象）     │
│  session/         SessionManager：内存或 Redis                │
│  cache/           CacheManager：内存或 Redis                  │
│  storage/         MinIO 对象存储（本地存储仅保留占位代码）    │
└───────────────┬───────────────────────┬──────────────────────┘
                │                       │
        PostgreSQL / MySQL          Redis / MinIO
```

补充说明：

- 根 `Cargo.toml` workspace 只包含 `bin/server`、`lib/uchat_client`、`crate/uchat_model`；`bin/client` 目录仍在仓库中，但没有加入 workspace，属于历史遗留代码。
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

- 服务端会话由 `SessionManagerTrait` 管理：默认 feature 使用 Redis（`session-redis`），关闭后可使用内存实现；会话默认过期时间 2 小时（Redis 分支滑动刷新）。
- 客户端 `ApiClient` 使用 `reqwest::cookie::Jar` 保存 `session_id`，登录成功时同时依赖 Set-Cookie 和本地兜底写入 Cookie；WebSocket 握手通过 Cookie 头携带 `session_id`。
- 当前客户端启动时固定进入登录页，尚未使用 SQLite 中保存的历史 session 自动恢复登录。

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

- 路由按 `/auth`、`/user`、`/friend`、`/group`、`/message`、`/manager` 分组（见 `bin/server/src/server/route/`）。
- 普通接口通过 `auth_with_session` 包装认证：从 Cookie 读取 `session_id`，调用 `SessionManagerTrait::check_session` 取得用户 ID，再把 `Arc<Mutex<Request>>` 与用户 ID 交给业务闭包。
- 响应统一包装为 `RequestResponse<T> { status, code, message, data }`，其 `IntoResponse` 同时把 `code` 映射为 HTTP 状态码；业务错误目前多数直接返回数据库/内部错误字符串。
- 服务端 `AppState` 只有两个全局锁：`request: Arc<Mutex<Request>>` 与 `manager: Arc<Mutex<Manager>>`。handler 在业务闭包内再次 `lock().await`，并在持有锁期间执行数据库/缓存/对象存储等异步调用。

### 2.3 管理后台接口

- `/manager/**` 下大多数 handler 自行读取 Cookie 并通过 `SessionManagerTrait::check_session_role` 检查 `RoleType::Admin`。
- **例外（高风险）**：`GET /manager/` 的 `handle_admin_dashboard` 没有鉴权，直接根据 query 参数执行 `clear_all` / `remove_user` 操作，并在 HTML 中输出在线用户、原始 session_id 与 IP。该项已登记到 [iteration-plan.md](iteration-plan.md) 的 `ISSUE-002`。

### 2.4 WebSocket 实时通道与协议

模型层同时存在两套编码：

1. **REST JSON**：`RequestResponse<T>`、请求 DTO 等基于 `serde_json`；目前服务端 WebSocket 文本消息也使用 `serde_json` 序列化 `ClientMessage` / `ServerMessage`。
2. **自定义二进制帧**：`crate/uchat_model/src/frame.rs` 定义固定的 11 字节帧头：

   ```text
   [ magic(2)="IM" | version(1)=1 | dir(1) | kind(1) | flags(2) | payload_len(4) | payload... ]
   ```

   `ClientMessage`（C2S）与 `ServerMessage`（S2C）实现 `FrameCodec`；`PublicEvent` 也有独立二进制编解码。

当前服务端与客户端的实际行为如下：

| 方向 | 发送方当前行为 | 接收方当前行为 | 结果 |
|------|----------------|----------------|------|
| 客户端 → 服务端 | `lib/uchat_client/src/ws/mod.rs` 发送 `Message::Binary(ClientMessage::to_frame())` | `bin/server/src/api/handler/ws/mod.rs` 只解析 `Message::Text` JSON，`Message::Binary` 分支为空 | 私聊/群聊消息不会入库或转发 |
| 服务端 → 客户端（消息） | `bin/server/src/api/request/message.rs` 用 `serde_json::to_string(&ServerMessage)` 发送 `Message::Text` | `lib/uchat_client/src/ws/mod.rs` 只处理 `Message::Binary` 并调用 `ServerMessage::from_frame` | 客户端忽略服务端消息 |
| 服务端 → 客户端（事件） | `api/request/utils.rs::event_broadcast` 用 JSON Text 广播 `ServerMessage::Event` | 同上，只处理 Binary | 上线/下线/资料更新事件不会被客户端处理 |

这是当前实时聊天链路不work的直接原因，作为 P0 事项登记为 `ISSUE-001`。后续需要在 ADR 中确定唯一协议（推荐统一为 `uchat_model::frame` 二进制帧，或统一为 JSON Text），并引入协议版本/能力协商与帧大小上限。

### 2.5 客户端增量同步与本地缓存

```mermaid
flowchart LR
    Login["登录成功 / connect_ws / 手动同步"] --> Sync["SyncService::sync_all"]
    Sync --> Contacts["sync_contacts：按更新时间戳拉取联系人"]
    Contacts --> SQLiteC["SQLite users/groups + sync_meta"]
    Sync --> Msgs["sync_messages：按 last_message_ts 游标分页拉取"]
    Msgs --> API["GET /message/*/after?timestamp=&limit="]
    API --> SQLiteM["SQLite messages/conversations"]
    Sync --> Avatars["cache_avatars：逐个下载头像文件"]
    Avatars --> Files["data_dir/avatars/*"]
    SQLiteM --> Events["ClientEvent::NewMessage / ContactsUpdated / SyncCompleted"]
    Events --> FRB["register_event_listener StreamSink"]
    FRB --> Riverpod["providers 刷新会话/通讯录"]
```

- 本地 SQLite 表：`sync_meta`、`users`、`groups`、`conversations`、`messages`、`sessions`；头像文件保存在应用数据目录 `avatars/`。
- `Storage::new` 建表后会扫描旧数据目录中的 `contacts.json`、`msg_u_*.json`、`msg_g_*.json` 并导入 SQLite（当前每次启动都会重复扫描，尚未记录迁移标记）。
- 同步游标保存在 `sync_meta` 的 `last_message_ts` / `last_group_message_ts`，服务端接口按 `timestamp > after` + `LIMIT` 查询；客户端把每批最大 timestamp 作为下一轮游标。
- 客户端事件通过 `tokio::sync::broadcast` 广播，FRB 侧 `register_event_listener` 将 `ClientEvent` 转为 `ClientEventDto` 推给 Dart `StreamProvider`；广播容量 256，落后时会丢弃并继续。
- 当前同步与时间戳相关约束：
  - 服务端消息时间戳使用 `Utc::now().timestamp_millis()`（毫秒），而模型注释、Flutter 列表/气泡的显示换算与客户端乐观消息使用秒级换算，单位不一致；
  - 仅用 `timestamp > after` 无法处理同一毫秒内的多条消息，达到 `limit` 后可能漏消息；
  - `AfterTimestampQuery.limit` 没有服务端上限校验（客户端默认 500）；
  - `SyncService::open_conversation` 只拉取一次 500 条增量；`sync_messages` 在登录/连接 WebSocket 期间同步执行并阻塞客户端全局锁。

以上同步一致性问题归入 `ISSUE-005`，存储与生命周期问题归入 `ISSUE-008`/`ISSUE-009`。

### 2.6 事件与在线状态

- 用户登录/退出时，`api/request/user.rs` 构造 `Event` 并调用 `event_broadcast`；事件通过好友列表缓存 `get_friends_ids` 找到好友，再尝试以 JSON Text 广播 `ServerMessage::Event(PublicEvent)`。
- `Event.event_id` 目前固定为 `0`，`EventKind` 与事件内容存在不完全对应（如 `LoginOut` 也使用 `LoginIn`）；事件仅面向好友，群组/资料更新广播范围尚未完善。
- 客户端 `handle_public_event` 会把 `LoginIn`/`LoginOut`/`UpdateProfile` 转为 `ClientEvent::ContactsUpdated`，但没有实际发放 `OnlineStatusChanged`（后续可结合在线状态查询或事件载荷实现）。
- `bin/server/src/event_manager/` 目前只有说明文件与空模块，未接入服务；多实例部署时事件广播仍依赖单实例内存中的会话/连接。

### 2.7 数据存储层

- **服务端关系库**：`db::DB` 由 `InitDB + UserDB + FriendDB + GroupDB + MessageDB + ManagerDB` 组合而成；MySQL 与 PostgreSQL 各自实现同一 trait，SQL 与结构映射存在重复维护。
- **SQLx 离线缓存**：仓库 `.sqlx/` 目录目前包含 40 个 PostgreSQL 查询缓存（无 MySQL 条目）。`tools/README.md` 给出的 `cargo sqlx prepare` 命令也只针对 PostgreSQL；启用 `mysql` feature 时无法仅依靠现有 `.sqlx` 离线构建。
- **初始化脚本**：`tools/init_postgresql.py` / `tools/init_mysql.py` 直接执行建表、索引、视图和触发器脚本，没有版本化迁移表/schema 版本校验。
- **Session/Cache**：`session-redis` 与 `cache-redis` 默认启用；关闭 feature 时使用内存实现。配置结构体中 `redis.sessions/events/cache` 三个实例字段始终存在，`config.toml.example` 目前仍是单个 `[redis]` 节的旧格式，需要修正（`ISSUE-003`）。
- **对象存储**：`StorageBackend::Minio` 在启动时硬编码启用并执行 `test_connection()`，MinIO 不可用会导致服务启动失败；本地存储实现只有注释占位。
- **启动失败处理**：数据库/Redis/MinIO 初始化失败时服务端多处 `panic!`，`main` 中 `start()` 返回错误后进程仍以成功码退出，缺少就绪检查与优雅关闭。

## 3. 模块职责与目录

```text
.
├── bin/
│   ├── server/                 # axum 服务端（当前 workspace 成员）
│   └── client/                 # 历史遗留客户端目录（不在 workspace，未编译）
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
├── config.toml.example         # 配置模板（需与 config/model.rs 对齐）
├── .env                        # 当前已跟踪的环境变量文件（应改为 .env.example）
├── README.md / CONTRIBUTING.md / CHANGELOG.md / LICENSE
└── doc/                        # 旧文档目录（建议迁移到 docs/api）
```

Flutter 端目录职责：

- `lib/screens/`：页面级 UI 与交互，当前包含 `login_screen`、`main_shell`、`chats_tab`、`contacts_tab`、`profile_tab`、`chat_screen`、`server_settings_sheet`。
- `lib/providers/app_providers.dart`：Riverpod 状态入口（`settingsServiceProvider`、`chatRepositoryProvider`、`serverUrlProvider`、`clientStateProvider`、`conversationsProvider`、`contactsProvider`、`eventStreamProvider`）。
- `lib/repositories/chat_repository.dart`：包装 FRB 生成 API，处理本地数据目录与事件消息解析。
- `lib/services/settings_service.dart`：`shared_preferences` 保存服务器地址（默认 `http://127.0.0.1:8080`，与服务端默认端口 `25597` 不一致，见 `ISSUE-014`）。
- `lib/src/rust/api/**` 与 `lib/src/rust/api/frb_generated*.dart`、`rust/src/frb_generated.rs`：`flutter_rust_bridge` 生成文件，禁止手改。

## 4. 当前约束与已知风险

下列问题在 [iteration-plan.md](iteration-plan.md) 中均有编号、证据、目标与验收标准：

| 领域 | 当前事实 | 问题编号 |
|------|----------|----------|
| 实时消息 | 客户端二进制帧与服务端 JSON 文本双向不一致，消息/事件链路不通 | ISSUE-001 |
| 管理后台 | `GET /manager/` 未鉴权即可清空/移除会话并暴露 session_id/IP | ISSUE-002 |
| 配置与密钥 | 启动日志打印完整配置（含数据库/Redis/MinIO 凭据）；示例配置与解析结构不一致 | ISSUE-003 |
| 认证安全 | bcrypt cost 4、UUID v7 会话令牌、Cookie 缺 Secure/Max-Age、退出未清 Cookie、错误信息暴露 | ISSUE-004 |
| 同步一致性 | 毫秒/秒单位混用；仅按 timestamp 游标分页会漏同毫秒消息；limit 无上限；同步阻塞锁 | ISSUE-005 |
| 服务端并发 | 全局 `Arc<Mutex<Request/Manager>>` 覆盖 DB/Redis 调用，串行化请求 | ISSUE-006 |
| 输入/授权 | 群消息读取/发送缺少成员校验；头像/消息/用户名缺少大小与内容校验；对象路径直接拼文件名 | ISSUE-007 |
| 客户端存储 | SQLite 无 schema 版本；Mutex 阻塞；JSON 迁移每次重复；头像下载无上限/安全校验 | ISSUE-008 |
| 客户端生命周期 | WS 无自动重连/失败状态；旧连接/监听任务未取消；未实现自动登录；事件广播落后丢弃 | ISSUE-009 |
| 数据库 | 双数据库 SQL 重复维护；仅 PostgreSQL SQLx 缓存；无版本化迁移；缺少稳定 keyset 索引 | ISSUE-010 |
| 工程保障 | Rust 无测试、Flutter 仅一个 smoke test；无 CI/工具链固定；fmt/clippy 未过；swagger 构建依赖外网下载 | ISSUE-011 |
| 仓库/文档 | `bin/client` 遗留、重复 FFI 模块、版本号多处不一致、README/示例配置/OpenAPI 漂移 | ISSUE-012 |
| 运维可观测性 | 无 health/ready、结构化日志、优雅关闭；MinIO/Redis 强依赖启动；无本地 compose | ISSUE-013 |
| Flutter 体验 | 中文硬编码无 i18n、默认端口错误、资料/密码修改错误处理不足、缺少头像上传/群成员选择等 | ISSUE-014 |

> 说明：架构文档只描述当前实现与风险，不把计划中的目标写成已完成。实现变化后需同步修订本文件与相关 ADR。
