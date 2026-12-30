# Uchat 迭代计划与问题登记

本文档是当前**活跃问题**（缺陷、架构风险、工程治理任务）的唯一登记入口。

- 架构现状：[architecture.md](architecture.md)
- 开发与验证规范：[development.md](development.md)
- 产品功能候选：[feature-roadmap.md](feature-roadmap.md)
- 架构决策：[adr/README.md](adr/README.md)
- 文档总索引：[README.md](README.md)

> 本轮检视基线：代码提交 `7181e41`（文档整理提交 `aefdbc9`）；阶段 1 P0 实现见各条目“进展”。本地已通过 `docker compose` 启动 PostgreSQL/Redis/S3 兼容存储（`pgsty/silo`）并完成 PostgreSQL + 真实 WebSocket 集成验证；MySQL 与客户端安全存储等验证项仍明确标注待办。

## 1. 使用与维护规则

### 1.1 优先级

| 优先级 | 含义 | 处理原则 |
|--------|------|----------|
| **P0** | 核心链路不可用、未授权访问/凭据泄漏、消息数据丢失或明确安全问题 | 优先处理；必须补回归测试；安全类需说明攻击面与修复证据 |
| **P1** | 重要架构风险、并发/稳定性、数据迁移、测试与构建治理 | P0 之后按批次推进；可分阶段交付，但每阶段需可验证 |
| **P2** | 体验优化、运维完善与需要先做产品/结构评估的事项 | 按反馈与投入产出排期，评估结论需回写 |

### 1.2 状态

| 状态 | 含义 |
|------|------|
| `待办` | 已确认需要处理，尚未开始 |
| `进行中` | 正在实现或分阶段实施 |
| `待验收` | 实现与本地测试完成，等待完整门禁/环境验证 |
| `搁置` | 暂缓处理，需记录原因与重新评估条件 |

标记完成前必须满足：实现落地、验收标准有证据、相关文档同步；随后从活跃表移除并归档到历史/变更记录。未通过验收不得仅凭代码修改标完成。

### 1.3 编号规则

- 新问题统一使用 `ISSUE-NNN`（三位递增）；不复用、不重排。
- 每个问题只保留一份活跃详情；总表与详情头部状态/优先级保持一致。
- 需求/方案变更需在条目“进展”中记录，不复制多份并行维护。

新条目模板：

```markdown
<a id="issue-nnn"></a>
### ISSUE-NNN 标题
- **状态**：待办
- **优先级**：P1
- **来源**：
- **关联**：
- **现状**：可复现现象、代码位置或证据（区分事实与推测）
- **目标**：要达成的行为、边界与兼容性要求
- **涉及文件**：
- **验收标准**：可验证的结果；需要新增的测试与不能依赖的环境
```

## 2. 活跃问题总表

| ID | 优先级 | 状态 | 领域 | 概述 |
|----|--------|------|------|------|
| [ISSUE-001](#issue-001) | P0 | 待验收 | 协议/实时消息 | WebSocket 统一二进制帧并加固解码边界；待 WS handler 级与真实集成验证 |
| [ISSUE-002](#issue-002) | P0 | 待验收 | 安全/管理后台 | 内部监听 + 独立 `uchat-admin` + 管理员中间件/审计/群聊管理 + Chrome 浏览器 E2E + 可信代理链 |
| [ISSUE-003](#issue-003) | P0 | 待验收 | 安全/配置 | 配置 Debug 脱敏、示例配置/文档对齐、`.env` 移出跟踪；待完整日志审计验证 |
| [ISSUE-004](#issue-004) | P0 | 待验收 | 认证/会话 | bcrypt cost 12 透明升级、256-bit 令牌、Cookie 属性/清除、Redis 共享登录限速、AES-256-GCM 客户端会话存储；待 HTTPS/TLS 部署 E2E |
| [ISSUE-005](#issue-005) | P0 | 待验收 | 同步/数据一致性 | 毫秒统一、keyset 游标、事务游标、SQLite 复合主键迁移、消息编辑撤回 `/message/changes` 离线补偿；PostgreSQL/MySQL 实库验证通过 |
| [ISSUE-006](#issue-006) | P1 | 待验收 | 服务端并发 | 移除全局业务互斥锁并迁移 bcrypt 到阻塞线程池；本地接口并发可用 |
| [ISSUE-007](#issue-007) | P1 | 待验收 | 服务端校验/授权 | 群成员授权、输入校验、头像魔数/大小与错误脱敏已完成；待补大规模自动化测试 |
| [ISSUE-008](#issue-008) | P1 | 待验收 | 客户端存储 | SQLite user_version v3/媒体 outbox/一次性 JSON 导入/spawn_blocking；AES-256-GCM 会话存储；头像安全缓存已完成 |
| [ISSUE-009](#issue-009) | P1 | 待验收 | 客户端生命周期 | 自动登录、WS rustls/退避重连/状态事件/清理、Lagged 补偿、离线编辑撤回/媒体重连补发已落地 |
| [ISSUE-010](#issue-010) | P1 | 待验收 | 数据层 | 版本化迁移 PostgreSQL v1~v6 / MySQL v1~v7 与 PostgreSQL 18.7 / MySQL 8.4 实库验证通过；初始化脚本复用迁移 |
| [ISSUE-011](#issue-011) | P1 | 待验收 | 测试/CI/构建 | 统一 workspace/单锁文件、共享 `uchat_logging`、server lib/bin、CI `--locked` + clippy/doc/OpenAPI diff + Flutter 测试 + FRB 2.13/latest stable |
| [ISSUE-012](#issue-012) | P1 | 待验收 | 仓库/文档/依赖 | 清理完成、根 VERSION 单一来源、OpenAPI 预生成文档已同步 59 个路径 |
| [ISSUE-013](#issue-013) | P2 | 待验收 | 运维/可观测性 | health/ready、请求/审计日志、优雅关闭、本地存储、Compose/Dockerfile、可选推送网关已完成 |
| [ISSUE-014](#issue-014) | P2 | 待验收 | Flutter 体验 | 自动登录、端口对齐、社交/群管理、头像/媒体、i18n/material_ui、原生文件选择器、极光推送、诊断日志与关键路径 widget 测试已落地 |

## 3. 执行批次与实施记录

### 3.1 推荐批次

| 阶段 | 条目 | 目标 | 依赖/说明 |
|------|------|------|-----------|
| 阶段 0（本轮） | 已完成现有代码提交；文档与计划待审阅 | 先保存当前工作，建立文档基线与问题台账 | 文档/模板改动待确认后再提交 |
| 阶段 1（P0 可用与安全） | `ISSUE-001`、`ISSUE-002`、`ISSUE-003`、`ISSUE-004`、`ISSUE-005` | 实时消息可用；关闭未鉴权后台；凭据与认证基线；同步不漏消息；当前均进入待验收 | 代码与 19 个 Rust 单测已在容器通过；真实 WS/数据库集成与 Flutter 分析/测试待完成验证 |
| 阶段 2（P1 稳定与工程化） | `ISSUE-006`、`ISSUE-007`、`ISSUE-008`、`ISSUE-009`、`ISSUE-010`、`ISSUE-011`、`ISSUE-012` | 并发与授权/校验健全；本地存储可迁移；测试/CI 门禁与仓库整洁 | 010/011 的集成部分依赖基础设施；012 中已有本轮文档/模板整理 |
| 阶段 3（P2 与产品） | `ISSUE-013`、`ISSUE-014`、feature-roadmap 候选 | 运维可观测、开发环境一键化、Flutter 体验与功能补齐 | 按产品优先级选择 |

### 3.2 维护者拍板记录与待定事项

**已拍板（2026-12-27）：**

1. **本轮推进范围**：按推荐启动阶段 1 P0（`ISSUE-001`~`ISSUE-005`）；无数据库依赖的离线实现/测试先行，集成验证待环境就绪。
2. **WebSocket 协议选型（`ISSUE-001` / ADR-0002）**：选择方案 A——统一 `uchat_model::frame` 二进制帧，补版本协商与大小上限；REST 继续 JSON。
3. **文档整理**：确认后单独提交 `docs:` 提交（文档、配置模板、`.env` 移出跟踪、`doc/api` → `docs/api` 等）。
4. **基础设施建设方式**：允许后续在 Docker 中逐步拉取镜像并补 `docker-compose.yml`；网络较慢时耐心等待，不阻塞纯代码工作。

**待定事项：**

1. **分支与提交流程**：继续直接在 `master` 提交，或启用 `feature/*` 分支 + PR（并在后续加 CI）。
2. **数据库支持策略（`ISSUE-010`）**：PostgreSQL 作为主支持库并明确 MySQL 维护策略，还是继续双库等价维护（需双倍测试与 SQLx 缓存方案）。
3. **数据库初始化方式**：保留 Python 脚本 + 新增版本化迁移（如 `sqlx migrate`），或仅保留迁移工具；需在动手前确定。

## 4. 问题详情

> 说明：阶段 1 P0（`ISSUE-001`~`ISSUE-005`）的代码与 19 个 Rust 单元测试已落地；Flutter 侧 `analyze --no-fatal-infos` 与 `test` 已通过（仅 12 条 `material.dart` 弃用 info，迁移见 `ISSUE-014`）；本地 PostgreSQL/Redis/Silo 基础设施与真实 WebSocket `live_e2e`、HTTP 鉴权/限速/Cookie、同时间戳 keyset 分页均已实测通过。剩余差异（WS handler 级单测、显式协议版本/ACK、旧哈希重哈希 E2E、MySQL 验证、客户端安全存储/TLS 文档等）保留在各条目进展中，P0 条目暂标记“待验收”，验收项补齐后再归档。

### 4.1 P0 问题

<a id="issue-001"></a>
### ISSUE-001 WebSocket 双向协议不一致导致实时消息与事件不可用
- **状态**：待验收
- **优先级**：P0
- **来源**：第一轮整体检视（2026-12-27，基线 `7181e41`）
- **关联**：`docs/adr/0002-websocket-protocol.md`、`ISSUE-006`、`ISSUE-009`
- **进展**：采用方案 A（统一二进制帧，ADR-0002 Accepted）。已完成协议对齐：客户端/服务端统一 Binary 帧、Text 拒绝并关闭/告警；服务端消息/事件均改为 `to_frame()` 广播；`frame/message/PublicEvent` 增加帧/消息/事件长度上限、尾随字节/截断/方向/UTF-8 边界校验与单元测试（`cargo test` 已通过）；架构文档与 CHANGELOG 已同步。**本地 compose 基础设施上真实端到端 `live_e2e` 已通过**：双客户端登录登录态、私聊/群聊二进制收发、接收方本地 SQLite 入库与事件、毫秒时间戳、退出登录好友事件。剩余：WS handler 级不依赖数据库测试、显式版本/能力协商与 ACK/错误反馈细节。事件系统已补齐 Snowflake 风格 event_id（时间戳+节点+序列）、独立 LoginOut、`PublicEvent.actor_user_id`、好友/群成员按事件类型广播、Redis Pub/Sub 跨实例广播（`redis.events`）以及客户端在线状态事件消费；事件时间戳统一毫秒；帧协议升级至 v3（ACK/Error/MessageUpdated/Typing）。
- **最新进展**：协议 v3 补齐 ACK/Error/消息编辑撤回/输入状态；`client_id` 服务端幂等表与重复提交降级；SQLite 媒体离线 outbox 与重连补发；`live_e2e` 覆盖编辑撤回增量查询、reading typing、幂等重放；PostgreSQL 18.7 与 MySQL 8.4 双库均通过。剩余：WS handler 级单测与显式能力协商。

- **现状（事实）**：
  - 客户端 `lib/uchat_client/src/ws/mod.rs` 写循环发送 `Message::Binary(msg.to_frame())`；读循环只处理 `Message::Binary` 并调用 `ServerMessage::from_frame`，`Message::Text` 仅 debug 日志。
  - 服务端 `bin/server/src/api/handler/ws/mod.rs` 只处理 `Message::Text` 并 `serde_json::from_str::<ClientMessage>`；`Message::Binary` 分支为空（仅日志）。
  - 服务端 `bin/server/src/api/request/message.rs` 的私聊/群聊广播与 `api/request/utils.rs::event_broadcast` 都发送 `serde_json` 生成的 `Message::Text`。
  - 结果：私聊/群聊消息不能入库/转发；服务端发出的消息与 `PublicEvent` 被客户端忽略；实时链路与事件链路均不可用。
- **目标**：
  1. 按 ADR-0002 拍板选型，统一 WebSocket 业务消息收发格式；服务端/客户端严格对等处理。
  2. 增加协议边界：单帧/单字段长度上限、拒绝截断/多余尾随字节/错误方向/非法 kind/非法 UTF-8，不允许无界分配或 panic。
  3. 服务端对不支持的方向/格式返回可识别错误并关闭/记录；客户端错误可观测。
  4. 补充协议编解码单元测试与不依赖数据库的 WS handler 测试；待基础设施就绪后补真实 WebSocket 端到端测试（私聊、群聊、发送方回显、在线事件）。
  5. 更新协议文档/ADR、OpenAPI 或架构说明及 CHANGELOG（用户可见行为）。
- **涉及文件**：`crate/uchat_model/src/{frame.rs,message.rs,event/content/public.rs}`、`bin/server/src/api/handler/ws/mod.rs`、`bin/server/src/api/request/{message.rs,utils.rs,user.rs}`、`lib/uchat_client/src/ws/{mod.rs,handler.rs}`、`docs/adr/`。
- **验收标准**：
  - `cargo test` 覆盖 `ClientMessage`/`ServerMessage`/`PublicEvent` 往返与全部边界错误；
  - 不依赖数据库的测试证明 Binary 消息可被服务端解析、Text 被拒（或反之按拍板方案），客户端正确处理服务端消息/事件；
  - 集成环境可用时，真实双客户端 WebSocket 私聊/群聊收发与好友上下线事件通过；
  - 不引入对真实外网/真实数据库的单元测试依赖。

<a id="issue-002"></a>
### ISSUE-002 管理后台 `/manager/` 未鉴权且暴露会话信息
- **状态**：待验收
- **优先级**：P0
- **来源**：第一轮整体检视
- **关联**：`ISSUE-004`
- **进展**：已按 ADR-0003 完成管理面拆分。主服务公网路由移除 `/manager/**` 与 `/admin/**`；新增 `[admin]` 内部管理监听（默认 `127.0.0.1:25598`，可 `enabled=false` 关闭），仅内部管理监听器通过中间件信任 `X-Forwarded-For` 还原客户端 IP；公网与内部路由分别由 `public_router` / `admin_router` 构建。新增独立 Rust 服务 `bin/admin`（`uchat-admin`，默认 `127.0.0.1:25600`，上游 `UCHAT_ADMIN_UPSTREAM`）：内嵌 `admin/` 静态面板，/admin/ 提供页面；同源代理白名单 `/auth/{login,logout,check_session}`、`/manager`、`/manager/**`；对 POST/DELETE 等校验 `Origin`/`Referer` 与 `Host` 同源；所有响应添加 CSP、`X-Content-Type-Options`、`X-Frame-Options`、`Referrer-Policy`；代理覆盖写 `X-Forwarded-For`。原有 dashboard 只读脱敏与鉴权保留在内部管理路由。本地实测：公网 `/manager`、`/manager/`、`/admin/` 均 404；内部管理端口匿名 `/manager` 401；经 `uchat-admin` 用同源 Origin 登录 200 并透传 Cookie，无/错误 Origin 返回 403；代理后 `/auth/check_session` 返回 Admin、`/manager/user/count/list` 与角色修改正常；退出透传清除 Cookie；伪造 `X-Forwarded-For` 被代理覆盖，主服务日志记录真实对端 IP；管理服务 4 个单元测试通过。后续已统一 `require_admin` 中间件与 `audit` 审计日志、补充管理端群聊消息 API 与面板；剩余多级可信代理配置、真实浏览器 E2E（当前以 node --check/curl 与单元测试验证）。

- **现状**：
  - `bin/server/src/api/handler/manager/dashboard.rs` 的 `handle_admin_dashboard` 未检查 Cookie/session，也没有校验管理员角色。
  - `GET /manager/` 接受 `?action=clear_all` 与 `?action=remove_user&user_id=...`，可直接强制清空/移除用户会话。
  - 页面直接输出所有在线用户的原始 `session_id`、IP、创建时间。
  - 同目录其他 `/manager/**` handler 多数已检查 `role.is_admin()`，说明这里是遗漏。
- **目标**：
  1. 为 dashboard（及所有管理路由）加统一管理员鉴权中间件/包装，未登录返回 401、非管理员返回 403；移除通过 GET 修改状态的副作用（改 POST + CSRF/同源保护或直接下线旧 HTML 面板）。
  2. 页面/接口不展示原始 session_id（如需管理展示使用脱敏/哈希或独立 ID）；记录管理操作审计日志（操作者、动作、目标、时间）。
  3. 添加 handler 层测试或集成测试：匿名/普通用户 401/403，管理员可访问；确认不再泄露 session_id。
- **涉及文件**：`bin/server/src/api/handler/manager/dashboard.rs`、`bin/server/src/server/route/manager/**`、`bin/server/src/api/handler/auth.rs`、相关测试与文档。
- **验收标准**：
  - 无 Cookie 或普通用户访问 `/manager/` 及各管理接口被拒绝（401/403），管理员访问正常；
  - 响应 HTML/JSON 不含完整 session_id；
  - 非 GET 的修改动作具备 CSRF/来源保护策略，且有测试覆盖。

<a id="issue-003"></a>
### ISSUE-003 敏感配置输出与示例配置/文档不一致
- **状态**：待验收
- **优先级**：P0
- **来源**：第一轮整体检视
- **关联**：`ISSUE-004`、`ISSUE-012`
- **进展**：`DatabaseConfig`/`RedisInstance`/`MinioConfig` 自定义 Debug 脱敏；`main` 仅输出监听地址与数据库类型，配置/启动失败改为非零退出码；认证/管理/WS 日志移除密码与原始 session（改用 `session_fingerprint`）；`config.toml.example` 与 `README`/`.env.example`/`.gitignore` 已整理（文档提交 `aefdbc9`）；新增配置解析与 Debug 脱敏测试。剩余：启动托管环境中的真实凭据轮换提醒、其它接口日志持续审计。
- **现状**：
  - `bin/server/src/main.rs` 启动配置加载成功后执行 `info!("配置加载成功：{:?}", config)`，`AppConfig` 派生 `Debug`，会把数据库 URL（含密码）、Redis URL（含密码）、MinIO `secret_key` 写入日志。
  - `config.toml.example` 使用单个 `[redis] url`，而 `bin/server/src/config/model.rs` 要求 `[redis.sessions]`、`[redis.events]`、`[redis.cache]`（三处 `url`），按示例配置无法启动。
  - 根 `README.md` 指示 `cp .env.example .env` 但仓库没有 `.env.example`；`.env` 被跟踪；README 还写 Rust >= 1.75（edition 2024 实际需要 >= 1.85）、只描述 MySQL 初始化（已有 PostgreSQL）、目录结构仍写 `uchat_protocol` 与未使用的 `bin/client`。
  - 工作区存在本地 `config.toml`（已被 `.gitignore` 忽略），内含真实连接凭据；不得提交或粘贴到日志/文档。
- **目标**：
  1. 移除/脱敏配置 Debug 输出（实现自定义 `Debug` 或只输出非敏感字段/主机端口）；全仓库审查日志、错误响应、panic 信息不打印密码/token/连接串。
  2. 修正 `config.toml.example` 与配置模型、feature 说明一致；补充 `.env.example`（仅非敏感默认值）；决定是否取消跟踪 `.env`（推荐：跟踪 `.env.example`，忽略 `.env`）。
  3. 更新 README/文档中的工具链要求、初始化步骤（PostgreSQL/MySQL）、目录结构、默认端口等；与 `docs/` 链接对齐。
  4. 新增配置解析测试（示例配置可反序列化；缺少/多余字段行为明确）。
  5. 提醒维护者：本地真实凭据如曾进入任何日志/共享环境，建议轮换；后续不要把 `config.toml` 提交。
- **涉及文件**：`bin/server/src/config/**`、`bin/server/src/main.rs`、`config.toml.example`、`.env.example`、`.gitignore`、`README.md`、`tools/README.md`、相关测试。
- **验收标准**：
  - 启动日志不含任何密码/secret 字段（测试或代码审阅）；
  - 复制配置模板并按说明填写即可通过配置解析测试；
  - 文档命令可复现且无断链；`.env` 不被意外提交；
  - 文档/模板整理已随 `aefdbc9` 提交；配置脱敏与相关测试已随阶段 1 P0 实现落地。

<a id="issue-004"></a>
### ISSUE-004 认证与会话安全基线不足
- **状态**：待验收
- **优先级**：P0
- **来源**：第一轮整体检视
- **关联**：`ISSUE-002`、`ISSUE-003`、`ISSUE-005`
- **进展**：新增 `server/src/security.rs`：bcrypt cost 12、登录成功透明重哈希、256-bit 随机会话令牌（64 hex）、按 IP 登录失败滑动窗口限速；认证相关数据库/内部错误改为通用提示，登录失败统一凭据无效不区分用户存在性；Cookie 通过 `authentication/cookie.rs` 统一生成/清除，`[server]` 新增 `cookie_secure`/`session_expire_secs`（有默认值）；新增哈希/令牌/限速/Cookie 单元测试。**本地真实服务端验证**：不存在用户与错误密码均返回 401 统一文案；连续 10 次失败后第 11 次返回 429；登录 Set-Cookie 含 `HttpOnly/SameSite=Lax/Max-Age=7200`，退出返回 `Max-Age=0` 清除 Cookie；管理员登录后 200、普通用户 403。- **最新进展**：新增客户端 AES-256-GCM 加密会话文件（设备密钥 `0600`）并自动迁移旧 SQLite 明文会话；登录限速支持 Redis 共享计数 `login_fail:{ip}`（无 redis feature 时内存降级）；单测覆盖会话加解密、篡改/损坏回退与限速。剩余：HTTPS/TLS 部署说明、旧 cost 哈希在线重哈希端到端断言。

- **现状**：
  - `bin/server/src/api/request/user.rs` 注册与改密使用 `bcrypt::hash(password, 4)`，cost=4 过低。
  - 登录会话 ID 使用 `Uuid::now_v7().to_string()`（时间戳+随机，非专用 256-bit 会话令牌）；客户端会把 session 明文存入 SQLite `sessions` 表。
  - 新加的登录 Cookie 为 `session_id=...; Path=/; HttpOnly; SameSite=Lax`，缺少 `Secure`（HTTPS 场景）与明确 `Max-Age`/过期策略；退出登录未下发清除 Cookie 的 `Set-Cookie`（仅客户端本地清理）。
  - 登录对“用户不存在”返回 404、密码错误返回 401，可枚举用户；数据库/内部错误字符串直接放入 `RequestResponse.message` 返回客户端；无登录失败限速/审计。
  - 客户端登录失败、注册、改密等调用缺统一重试/提示策略（后续 UI 联动）。
- **目标**：
  1. 密码哈希升级到合理成本（如 bcrypt >= 10/12 或 Argon2id），旧哈希登录成功后透明重哈希；补充哈希/校验测试。
  2. 使用 CSPRNG 生成至少 256-bit 随机、不透明的 session 令牌；服务端统一设置/清理 Cookie（`HttpOnly; SameSite=Lax`，HTTPS 部署支持 `Secure`，配置化 `Max-Age` 与 session TTL）。
  3. 登录/重置密码错误统一对外语义并脱敏内部错误；对登录尝试增加基础限速/失败审计（单实例内存或 Redis 方案需明确）。
  4. 客户端会话持久化安全评估（至少不记录明文日志；后续可接入系统安全存储/keyring，列入改进）。
  5. 测试覆盖：Cookie 属性、退出清除、登录错误不泄漏用户存在性、限速、配置 Secure 行为。
- **涉及文件**：`bin/server/src/api/request/user.rs`、`bin/server/src/api/handler/request/authentication/{login.rs,logout.rs,password.rs}`、`bin/server/src/session/**`、`lib/uchat_client/src/{api/auth.rs,storage/mod.rs}`、相关测试与文档。
- **验收标准**：
  - 新密码哈希成本达标且登录兼容旧哈希；会话令牌随机性与长度测试通过；
  - Cookie 设置/清除行为符合配置与测试；错误响应不包含数据库细节；
  - 限速/审计策略有测试或明确配置说明；
  - 不在日志/异常/文档出现真实凭据。

<a id="issue-005"></a>
### ISSUE-005 同步游标、分页与时间戳语义导致漏消息/错序
- **状态**：待验收
- **优先级**：P0
- **来源**：第一轮整体检视
- **关联**：`ISSUE-001`、`ISSUE-008`
- **进展**：全链路消息时间戳统一为毫秒（Flutter 显示/乐观消息修正）；`AfterTimestampQuery` 增加可选 `after_id` 与 `clamp_after_limit(1..=500)`；PostgreSQL/MySQL 四个增量查询改为运行时 `query_as`，按 `(timestamp, id)` keyset 条件与排序，旧 `after_id` 缺失保持 `timestamp > ts` 兼容，脚本补充组合索引；客户端每类消息分别保存 `(ts, id)` 游标，`Storage::apply_sync_batch` 在单事务内写消息与游标，同步循环推进并在不前进时中断告警；`open_conversation` 循环拉取；SQLite `messages` 主键升级为 `(is_group, message_id)` 并带旧库迁移及测试；本地分页增加 `before_id`（FRB 绑定已同步补充），有存储/游标相关单测（共 6 个客户端测试）。**本地 PostgreSQL 实测**：插入同毫秒 5 条消息后 `limit=2` 分页按 `(timestamp,id)` 连续翻页无重复/遗漏，`after_id` 可排除边界消息，`limit=0` 被裁剪为 1；`live_e2e` 私聊/群聊消息与同步通过。- **最新进展**：新增 `/message/changes` 增量接口与客户端 SQLite `apply_message_changes` 游标，离线期间编辑/撤回重连可补偿；MySQL 8.4 实库完成同毫秒分页/keyset 验证与 `live_e2e`；Flutter `analyze` 零 issue、关键路径 widget 测试通过。剩余：模拟中途写入/失败回滚的更完整集成测试。

- **现状**：
  - 服务端消息写入使用 `Utc::now().timestamp_millis()`（毫秒，见 `db/postgresql/message.rs` 的 `add_message`/`add_group_message` 与 MySQL 对应实现），而 `uchat_model` 注释/Flutter 展示逻辑按秒换算（`DateTime.fromMillisecondsSinceEpoch(ts * 1000)`），客户端乐观消息用秒（`millisecondsSinceEpoch ~/ 1000`）；单位不一致会导致时间显示和游标错误。
  - 增量接口按 `timestamp > after ORDER BY timestamp ASC LIMIT ?` 查询（PostgreSQL/MySQL 已加 `limit`），默认 500 且未在服务端限制最大值/0 值；同一毫秒内超过 limit 或同时间戳多条消息会被 `timestamp > after` 跳过（静默漏消息）。
  - 客户端 `SyncService::sync_messages` 以批次最大 timestamp 更新 `sync_meta`，跨批/失败重试边界可能丢消息；`apply_id_message_pairs` 对每个 peer 只发最后一条 `NewMessage` 事件；`open_conversation` 只拉一次 500 条；`upsert_messages` 冲突忽略但游标仍推进。
  - 客户端 `message_id` 为 u64，SQLite/FFI 中以 i64 读写（`as i64`/`as u64`），极大 ID 存在截断/符号风险。
  - `SyncService::sync_all` 在登录/连接 WS 期间持有状态锁同步网络请求并顺序下载全部头像。
- **目标**：
  1. 明确并统一时间戳单位（推荐毫秒全链路，或统一秒；在模型/接口文档/DB/客户端/Flutter 中一致），修正 Flutter 显示换算和乐观消息。
  2. 增量/分页改为稳定 keyset 游标（`(timestamp, message_id)` 或仅按消息 ID），提供兼容的 `after_ts + after_id`/opaque cursor 接口；服务端对 `limit` 做严格范围校验（如 1..=200/500，默认值文档化），并按 `timestamp, id` 排序与建索引。
  3. 客户端只有在批次成功写入 SQLite 后才提交游标（与消息写入同事务）；循环拉取直到不足一页/无新数据；处理重复、乱序与缺口；事件按需要逐条或明确批量语义。
  4. `open_conversation` 支持循环/补全策略；头像缓存异步限流、设大小/类型/域名限制（可与 `ISSUE-008` 合并实施）。
  5. 单元测试覆盖同时间戳多条、恰好 limit 条、分页中途新增、重复投递、失败回滚、毫秒/秒显示换算；集成测试待 DB 就绪后补。
- **涉及文件**：`crate/uchat_model/src/{model.rs,request/request_body.rs}`、`bin/server/src/db/{mysql,postgresql}/message.rs`、`bin/server/src/db/mod.rs`、`bin/server/src/api/request/{messages.rs,message.rs}`、`bin/server/src/api/handler/request/message/**`、`lib/uchat_client/src/{sync/mod.rs,storage/mod.rs,ws/handler.rs}`、`flutter/uchat_app/lib/{widgets/conversation_tile.dart,widgets/message_bubble.dart,screens/chat_screen.dart}`、`tools/init_*.py`、测试。
- **验收标准**：
  - 定义清晰的时间戳单位并在全部层一致；测试覆盖换算；
  - 同毫秒多条/超过 limit/中途写入场景下客户端同步无漏消息、无重复、顺序稳定；
  - 服务端 limit 越界被拒绝或裁剪并返回明确错误；游标在失败/崩溃后不跳消息；
  - SQLite/FFI 大 message_id 用例不截断（或模型/存储统一调整 ID 策略）。

### 4.2 P1 待办

<a id="issue-006"></a>
### ISSUE-006 服务端全局互斥锁覆盖异步 I/O 导致请求串行化
- **状态**：待办
- **优先级**：P1
- **来源**：第一轮整体检视
- **关联**：`ISSUE-005`、`ISSUE-007`、`ISSUE-011`
- **进展（2026-12-27）**：`AppState` 改为 `Arc<Request>`/`Arc<Manager>`，移除覆盖异步 I/O 的全局 `tokio::sync::Mutex`；handler 不再持有跨 await 业务锁。注册/登录/改密/透明重哈希的 bcrypt 计算迁移到 `security::*_blocking`（`spawn_blocking`），避免阻塞异步运行时线程；登录限速器保持内部并发安全。已验证 10 个服务端单测通过，并本地实测认证/授权/限速回归正常。
- **现状**：
  - `bin/server/src/server/mod.rs` 的 `AppState` 持有 `Arc<Mutex<Request>>` 与 `Arc<Mutex<Manager>>`（tokio Mutex）。
  - `auth_with_session` 先锁 Request 做 session 检查再释放，但业务闭包内 handler 再次 `req.lock().await` 并持有到整个异步业务（DB/Redis/MinIO 网络请求）结束；`Request` 内部字段本身已是 `Arc<dyn Trait>`/克隆句柄，外层锁没有保护共享可变状态的实际必要。
  - 管理后台同样在持有 Manager 锁期间访问 DB/会话操作；所有普通请求与管理请求务实上被串行化，慢 DB/存储会阻塞其他用户。
- **目标**：
  1. 评估并移除 `Arc<Mutex<Request/Manager>>` 粗粒度锁：优先改为不可变服务上下文（`Arc` 共享 trait 对象）或按领域拆分锁/actor；确保 session 校验与业务处理不重复持锁。
  2. 所有可能慢的 I/O、加密/密码哈希（登录/注册/改密）移出全局锁，必要时使用 `spawn_blocking` 或独立线程池；设置合理超时与取消。
  3. 保持对外 HTTP/WS 行为不变，补并发测试（使用延迟假 DB/存储验证不同请求并行）与基准/延迟记录。
- **涉及文件**：`bin/server/src/server/mod.rs`、`bin/server/src/api/handler/auth.rs`、`bin/server/src/api/handler/request/**`、`bin/server/src/api/handler/manager/**`、`bin/server/src/api/request/**`、`bin/server/src/api/manager/**`。
- **验收标准**：
  - 代码中不再有覆盖 await 调用的全局业务互斥锁（或仅保留最小临界区并有说明）；
  - 并发测试证明慢请求不阻塞其他无关请求/心跳；
  - 现有接口契约与测试不回归。

<a id="issue-007"></a>
### ISSUE-007 服务端输入校验、授权与错误响应边界不足
- **状态**：待办
- **优先级**：P1
- **来源**：第一轮整体检视
- **关联**：`ISSUE-002`、`ISSUE-004`、`ISSUE-010`
- **进展（2026-12-27）**：群聊消息读取（历史/增量/最新时间戳）、群信息/成员查询及群消息发送均校验调用者为群成员，非成员返回 403；创建群校验名称/成员数量并去重；群消息/私聊消息校验非空与长度上限，私聊校验接收者存在及禁止给自己发消息；注册/改密/登录校验用户名与密码长度（≥8、≤128），登录限速同时覆盖超长密码；新增好友校验不能添加自己/目标用户存在并失效双方缓存；头像上传改为流式字段解析，限制 2 MiB，声明类型与文件魔数双重校验（PNG/JPEG/WebP），仅使用服务端生成的安全文件名；请求体统一 4 MiB 上限；用户/好友/群/消息路径内部错误统一脱敏为“服务器内部错误”，细节仅写日志。新增校验边界单测并通过；本地实测非成员读取群消息/群信息 403、短密码注册 400、超大/路径穿越头像 400。
- **现状**：
  - 群聊接口授权缺失：`handle_get_group_message`、`handle_get_group_messages_after_timestamp` 等用 `_uid` 丢弃调用者，未校验其是否群成员；`get_groupinfo`/`get_group_members` 同样仅凭 group_id；`send_to_group_v2` 未校验发送者在群内即写入/广播。私聊发送未校验接收者存在/关系（按产品规则需明确）；`add_friend` 未校验目标用户/自身。
  - 输入限制缺失：`AfterTimestampQuery.limit` 无最大值；消息内容无长度/空内容校验；用户名/密码无长度与字符策略；头像上传用 `field.bytes()` 无大小限制、`file_name` 直接拼入 MinIO object path（未清理路径穿越/特殊字符）；群名/成员列表校验不足。
  - 错误响应多直接返回 `format!("数据库错误：{}", e)` 等内部错误字符串；`RequestResponse.code` 与 HTTP 状态码混用，部分业务错误以 200/500 不一致返回。
  - `bin/server/src/api/handler/request/user/avatar.rs` 对 multipart 错误大量 `unwrap_or_default`，异常输入可能被当作空文件处理。
- **目标**：
  1. 为群聊读取/发送、群信息/成员、好友操作建立明确授权规则与实现（成员校验、管理员/所有者校验、对象存在性校验）；补对应 403/404/400 测试。
  2. 定义并落实输入长度/格式限制（用户名、密码、消息、群名、limit、分页、成员数量、multipart 文件大小与 MIME/魔数双重校验），清理上传文件名/路径，限制上传对象类型与大小。
  3. 统一错误模型与 HTTP 状态码；对客户端只返回脱敏错误码/消息，内部细节仅写日志（且日志不打印凭据）。
  4. 补充 handler/业务层测试（优先用假 DB trait/纯函数，不依赖真实数据库）。
- **涉及文件**：`bin/server/src/api/handler/request/{group,message,friend,user}/**`、`bin/server/src/api/request/{group,message,user,friend}.rs`、`bin/server/src/error.rs`、`bin/server/src/api/error.rs`、`crate/uchat_model/src/request/response.rs`、测试。
- **验收标准**：
  - 非群成员不能读取/发送群消息或查看受保护群信息；未授权操作有测试覆盖；
  - 超限/非法输入（超长消息、超大文件、非法文件名、limit 越界等）被拒绝且有测试；
  - 错误响应不含数据库/内部细节；HTTP 状态码与错误体一致；
  - 既有正常路径接口契约保持兼容或明确迁移文档。

<a id="issue-008"></a>
### ISSUE-008 客户端本地存储迁移、阻塞与头像缓存安全
- **状态**：待办
- **优先级**：P1
- **来源**：第一轮整体检视
- **关联**：`ISSUE-004`、`ISSUE-005`、`ISSUE-009`
- **进展（2026-12-27）**：引入 `PRAGMA user_version` schema 迁移（v1 基线并兼容旧单列主键 messages 表）；旧 JSON 导入在单事务内一次性执行并写入 `legacy_json_migrated` 标记，解析失败回滚、保留原文件并可在下次启动重试。所有 SQLite 公共读写改为 `spawn_blocking` 访问，Mutex 中毒改为恢复 guard，去掉 `unwrap` 崩溃路径。头像下载限制 10s 超时、2 MiB 上限、Content-Type 与魔数双重校验（PNG/JPEG/WebP）、拒绝公网 API 下访问内网/回环 URL，写入改为临时文件+rename 原子替换，限制扩展名白名单并按 64 MiB 上限淘汰最旧缓存；同步缓存头像改为最多 4 并发，并包含当前用户头像；任一缓存更新后发送 `ContactsUpdated`。- **最新进展**：schema 升至 v3（outbox 增加媒体类型/文件名/负载与消息变更游标）；新增 `secure_store.rs` AES-256-GCM 会话文件存储并自动迁移旧 SQLite 明文会话；客户端单测覆盖加密存储、媒体 outbox 与变更补偿；`cargo test` 通过。
- **现状**：
  - `lib/uchat_client/src/storage/mod.rs` 使用 `Arc<std::sync::Mutex<Connection>>`，在 async/FFI 调用路径中同步锁与同步 SQLite 操作可能阻塞运行时线程；错误处理中还有 `lock().unwrap()` 潜在中毒 panic。
  - SQLite 建表仅 `CREATE TABLE IF NOT EXISTS`，无 schema 版本表/迁移流程；旧 JSON 迁移（`contacts.json`、`msg_u_*.json`、`msg_g_*.json`）每次启动都会重新扫描导入，无完成标记/清理策略。
  - 表结构缺少消息去重/排序的复合索引细节与消息类型/状态扩展；message_id 以 i64 存储转换 u64；无数据保留/清理/加密策略（session 明文存储）。
  - `SyncService::cache_avatars` 顺序请求所有好友头像 URL，无大小上限、超时、内容类型/魔数校验；本地文件扩展名仅按 URL 后缀推断；`save_avatar` 直接 `std::fs::write`；任意 URL 可能被服务端数据控制导致客户端访问非预期网络/磁盘膨胀。
- **目标**：
  1. 引入 `PRAGMA user_version`（或迁移表）与顺序迁移函数；旧 JSON 迁移一次性执行并记录完成状态（失败可重试并保留原文件）；为迁移写测试（临时目录，不依赖真实用户数据）。
  2. 将 SQLite 连接访问改为 `tokio::task::spawn_blocking` 或专用阻塞线程/异步封装（或评估 `tokio-rusqlite`），去掉 `.unwrap()`，统一错误返回；确保不长时间持有连接锁。
  3. 头像下载设置超时、最大字节数、允许的 Content-Type/魔数校验、URL 安全策略（协议/域名白名单或限制为配置服务器域名），失败不阻塞同步；文件写入原子化并限制缓存总量/清理策略。
  4. 明确本地敏感数据（session）保护策略（至少不与日志混出，后续考虑 keyring）；补充存储单元测试（CRUD/游标/迁移/损坏处理/大 ID）。
- **涉及文件**：`lib/uchat_client/src/{storage/mod.rs,sync/mod.rs,state/mod.rs,lib.rs}`、`lib/uchat_client/Cargo.toml`、相关测试。
- **验收标准**：
  - 新旧数据库迁移测试通过，重复启动不重复导入；迁移失败不毁坏旧文件；
  - 异步操作不因 SQLite 锁阻塞其他 future（测试或代码审阅）；
  - 头像下载超限/非法类型/失败路径有测试且不拖垮同步；文件写入原子/安全；
  - 无 `.lock().unwrap()` 崩溃路径。

<a id="issue-009"></a>
### ISSUE-009 客户端 WebSocket 生命周期、自动登录与事件可靠性
- **状态**：待办
- **优先级**：P1
- **来源**：第一轮整体检视
- **关联**：`ISSUE-001`、`ISSUE-004`、`ISSUE-008`
- **进展（2026-12-27）**：`UchatClient::restore_session` 结合本地会话、`validate_session` 校验（区分 401/403 与网络错误，失效才清理本地会话）实现启动自动登录，并由 `init_client` 自动执行；API/WS 日志不输出原始 session。WebSocket 改用 `tokio-tungstenite` 的 `connect_async` + rustls native roots，支持 `ws://`/`wss://`；新增监督任务：连接超时 10 秒、断线指数退避+抖动自动重连（约 0.75s~30s）、401/403 识别为认证失败、重连成功后按游标补偿同步；连接状态通过 `ClientEvent::ConnectionStateChanged` 透传并在主界面展示重连横幅。`WsClient` 用 watch 取消信号关闭读写任务，`logout`/`shutdown`/`reset_client` 中止监督任务并清理连接；FFI 不再用外层全局锁包裹整个客户端网络操作；- **最新进展**：重连补偿同时拉取 `/message/changes` 应用离线编辑/撤回；媒体 outbox 通过 REST 补发并本地入库；`sessions` 明文读写切换为加密会话文件。
- **现状**：
  - `WsClient` 写循环有 30 秒 Ping，但读循环对关闭/错误仅退出，不通知上层更新连接状态、不自动重连/退避；`UchatClient::connect_ws` 仅在登录页调用一次，断线后无恢复。
  - `UchatClient` 外层 `Arc<Mutex<UchatClient>>` 在登录/同步/连接期间被整体锁住；`login` 与 `connect_ws` 重复调用 `sync_all` 并同步下载头像；`refresh_friends/groups` 只更新内存不落库。
  - `reset_client`/切换服务器直接替换全局客户端，旧 WS/事件订阅任务/广播通道未显式关闭，旧事件订阅可能悬挂；`logout` 对读取任务/事件流的清理不完整。
  - `WsContext.state` 未使用；事件广播容量 256，`Lagged` 时仅 continue 丢事件，无补偿同步；`ClientEvent::OnlineStatusChanged` 从未发出；`sync_meta`/contacts 更新在失败时状态不一致。
  - 保存的 SQLite session 未在启动时恢复自动登录；`storage` 中 session 与 API Cookie Jar 无恢复联动。
- **目标**：
  1. 明确连接状态机（disconnected/connecting/online/reconnecting/auth_failed），提供可观察状态给 Flutter；断线自动指数退避重连（带抖动/取消/最大间隔），重连后按游标补齐消息与事件；发送失败进入队列/提示。
  2. 拆分 `UchatClient` 内部锁粒度（不跨网络/同步持锁）；`connect_ws` 与登录流程解耦、可重入安全；`reset_client`/`logout` 彻底取消任务、关闭连接、清理订阅。
  3. 事件落后（Lagged）时触发补偿同步或状态重建；补齐在线状态事件或明确查询策略；补测试覆盖重连、关闭、清理、事件落后恢复（可用本地 mock/fake WS）。
  4. 评估并实现 session 自动恢复（依赖 `ISSUE-004`/`ISSUE-008` 的安全存储策略）。
- **涉及文件**：`lib/uchat_client/src/{lib.rs,ws/mod.rs,ws/handler.rs,sync/mod.rs,state/mod.rs,event/mod.rs,api/mod.rs}`、`flutter/uchat_app/rust/src/api.rs`、`flutter/uchat_app/lib/{providers/app_providers.dart,screens/login_screen.dart,screens/main_shell.dart}`、相关测试。
- **验收标准**：
  - 模拟服务端断线/重启后客户端自动重连并补齐消息，UI 有连接状态；
  - 退出/切换服务器后无旧连接/监听/后台同步继续运行（测试/检测）；
  - 事件落后可恢复；不再跨网络持全局锁；自动登录行为可测试（不依赖真实服务器可用 fake WS/本地测试）。

<a id="issue-010"></a>
### ISSUE-010 数据层：双数据库维护、SQLx 缓存与迁移治理
- **状态**：待办
- **优先级**：P1
- **来源**：第一轮整体检视
- **关联**：`ISSUE-005`、`ISSUE-007`、`ISSUE-011`
- **进展（2026-12-27）**：新增 `bin/server/src/db/migrations.rs` 与 `bin/server/migrations/{postgres,mysql}` 版本化迁移（v1 基线 + v2 社交/媒体/已读表及群角色列 + v3 联系人毫秒时间戳）；服务端启动自动建 `_uchat_migrations` 并顺序应用，已有 PostgreSQL 本地库从旧 schema 升级成功（`role` 列、好友申请/群申请/已读游标表均创建）。- **最新进展**：迁移扩展 v4（消息变更/幂等）与 v5（`push_tokens`/`push_outbox`），MySQL 追加 v6 清理旧触发器并改由 DB 实现单调时间戳推进；MySQL 8.4 实库通过迁移 v1~v6、API 与 `live_e2e`；`tools/init_postgresql.py`/`tools/init_mysql.py` 改为读取并执行同一批迁移文件与 `_uchat_migrations`；PostgreSQL 18.7 真实验证迁移 v1~v5、消息变更、幂等、推送重试与媒体 outbox；后续补充推送 provider 列（PostgreSQL v6 / MySQL v7），并在 PostgreSQL 18.7 升级与 MySQL 8.4 全新库上验证 JPush 模式。
- **现状**：
  - `bin/server/src/db/mysql/**` 与 `postgresql/**` 手工维护两套 SQL/trait 实现，字段类型转换（i32/u32/i64/u64、timestamp 毫秒）分散且易漂移；`MessageDB` 新加 `limit` 两套都需同步改。
  - `.sqlx/` 40 个离线缓存全部 `db_name: PostgreSQL`；`tools/README.md` 准备命令也只覆盖 PostgreSQL；启用 `mysql` feature 在离线模式无法编译。
  - 初始化依赖 Python 脚本直接建表/索引/视图/触发器，无 schema 版本表、无回滚/升级流程；代码启动不做 schema 校验。
  - 缺少匹配 keyset 分页的 `(timestamp, message_id)` 复合索引策略（现有索引按 sender/receiver/group/time），无消息时间戳/ID 排序约束文档。
  - `users.friends_updated_at/groups_updated_at` 依赖触发器更新时间，但群名/资料等变更是否全部触发未验证；MySQL/PostgreSQL schema 类型/默认值存在细节差异。
- **目标**：
  1. 明确主支持数据库策略（待维护者拍板：PostgreSQL 主支持 / 双库等价维护）；若双库保留，建立共享 SQL 层或 parity 测试与离线缓存方案（至少两套 `.sqlx` 或改用运行时 `query_as` 使离线构建不依赖数据库宏）。
  2. 引入版本化迁移（如 `sqlx migrate` 或自建 migrations 表 + 版本化 SQL 文件），初始化脚本与迁移关系明确；启动时或独立命令执行迁移并校验版本；补迁移测试/升级路径。
  3. 对照 `ISSUE-005` 调整表索引与排序键；统一 ID/时间戳类型约定；检查并补齐触发器覆盖的更新时间字段。
  4. 更新 SQLx 离线缓存生成文档与验证命令；CI/本地离线构建覆盖启用的 feature。
- **涉及文件**：`bin/server/src/db/**`、`tools/init_mysql.py`、`tools/init_postgresql.py`、`tools/README.md`、`.sqlx/**`、新增 `migrations/`、`bin/server/Cargo.toml`、文档。
- **验收标准**：
  - 选定策略下，`cargo check`/测试在离线与启用目标 feature 时可复现；
  - 版本化迁移可从空库与上一版本库升级，重复执行幂等有测试/记录；
  - 双库（若保留）关键查询结果一致并有测试；
  - 分页/同步查询使用合适索引（EXPLAIN 或说明）。

<a id="issue-011"></a>
### ISSUE-011 测试、CI、工具链与可复现构建缺口
- **状态**：待验收
- **优先级**：P1
- **来源**：第一轮整体检视
- **关联**：`ISSUE-001`、`ISSUE-005`、`ISSUE-010`
- **进展（2026-12-27）**：新增 `.github/workflows/ci.yml` 硬门禁：版本校验、`cargo fmt --check`、PostgreSQL check/test、MySQL feature check、PostgreSQL/MySQL `cargo clippy -- -D warnings`、管理 JS/浏览器 E2E 脚本语法检查、Flutter `analyze`（零 issue）/`test`；新增 `tools/check_version.py` 与根 `VERSION`；Rust 测试扩展到模型/客户端/服务端/管理服务及真实 live_e2e；- **最新进展**：工具链改为始终跟随最新 stable（`rust-toolchain.toml`/CI `stable`/Dockerfile `rust:latest`）；FRB 升级 2.13.0 并用 2.13.0 codegen 重生成绑定；CI 增加 Flutter Rust bridge fmt/clippy；Flutter 增加原生文件选择器（`file_selector`）与关键路径 widget 测试；OpenAPI 已同步新增 `/push/token`；PostgreSQL/MySQL 双库 clippy 与测试通过。
- **架构/日志进展（2026-12-30）**：新增共享 `crate/uchat_logging`（异步轮转/保留清理/panic hook/脱敏诊断/9 个单测），服务端 `[log]` 配置与 `LoggingConfig`、`bin/server` 拆为 `uchat_server` lib + 薄 main，管理服务无 panic 优雅关闭；Flutter bridge 并入根 workspace（单 `Cargo.lock`）并初始化持久化日志、新增 FRB 诊断 API、Dart `LogService` 与个人页诊断日志；工程配置补齐（clippy/editorconfig/gitattributes/audit/dependabot/模板/SECURITY/SUPPORT），CI 增加 `--locked`、`cargo doc -D warnings`、OpenAPI diff 与 `pub get --enforce-lockfile`。详见 `docs/adr/0004-shared-logging-and-workspace.md`。
- **现状**：
  - 历史状态：阶段 1 P0 新增 19 个 Rust 单测，Flutter 侧仅 smoke test，FRB 生成器 2.13.0 与依赖 2.11.1 不匹配；以上工具链/测试缺口已在最新进展中解决（FRB 2.13.0 codegen 重生成、关键路径 widget 测试、latest stable）。
  - 仓库没有 `.github/` CI、`rust-toolchain.toml`、clippy/deny 配置；历史提交直接进入 `master`，无自动门禁。
  - `cargo fmt --all -- --check` 对存量代码失败；`cargo check` 产生多处 warning（dead_code、unused must use、unused dependency `flutter_rust_bridge` 在 `lib/uchat_client`）。
  - 宿主机 OpenSSL 4.1 导致 `openssl-sys` 失败，需依赖特定容器；`utoipa-swagger-ui` 构建需访问 GitHub 下载 Swagger UI，受限网络无法构建默认 feature；预生成 OpenAPI 文档未同步 `limit`/`after_id`/新配置。
  - 当前 Flutter 验证需容器内带持久 pub-cache 执行 `flutter pub get / analyze / test`；已验证 `analyze --no-fatal-infos` 与 `test` 通过，但 Flutter 3.50.3 对 `flutter/material.dart` 的弃用 info（12 条）仍需迁移到 `material_ui` 或调整支持版本；本轮已同步 Flutter 3.50 解析后的 `pubspec.lock` 与 `analysis_options.yaml`。
- **目标**：
  1. 建立测试矩阵并优先补纯逻辑/离线可测部分：模型/帧/事件编解码边界、同步游标与 SQLite 存储迁移、认证配置、业务授权（用 fake DB trait）；涉及真实 DB/Redis/MinIO 的集成测试用 docker-compose/testcontainers 并按环境跳过或单独 job。
  2. 固定工具链（`rust-toolchain.toml`/版本说明、Flutter 容器版本说明），评估切换 rustls 消除系统 OpenSSL 依赖，明确 swagger 离线构建方案（本地 vendored 资源或 feature 分离）与 SQLx 缓存策略。
  3. 增加最小 CI：fmt（先独立格式提交）、clippy（逐步到 `-D warnings`）、check、test、Flutter analyze/test、生成文件一致性检查；声明最小权限。
  4. 维护 OpenAPI 生成/同步流程；修复 pre-commit/文档检查（断链、密钥扫描）。
- **涉及文件**：`.github/workflows/**`（新增）、`rust-toolchain.toml`（新增）、各 crate `Cargo.toml`、`bin/server/Cargo.toml`、`lib/uchat_client/Cargo.toml`、`flutter/uchat_app/**`、测试文件、`docs/api/**`、`tools/**`。
- **验收标准**：
  - 本地与 CI 均能执行统一验证命令并得到稳定结果（明确环境限制）；
  - 核心模型/存储/同步/授权测试覆盖并有回归用例；
  - 格式化与 clippy 门禁稳定通过（或记录分阶段门槛）；
  - OpenAPI 文档与代码一致，无网络依赖的离线构建路径有文档与验证。

<a id="issue-012"></a>
### ISSUE-012 仓库结构、依赖与版本/文档一致性清理
- **状态**：进行中（死代码/依赖清理已落地；版本号与 OpenAPI 同步待做）
- **优先级**：P1
- **来源**：第一轮整体检视
- **关联**：`ISSUE-003`、`ISSUE-011`
- **进展**：已移除未加入 workspace 的 `bin/client`、`lib/uchat_client/src/ffi` 重复 FFI 模块与未使用的 `flutter_rust_bridge` 依赖、未使用的 `state/model.rs`、空 `event_manager` 模块及空管理路由占位文件；新增独立 `admin/` 静态面板模块与 `bin/admin`（`uchat-admin`）Rust 服务，主服务与管理面监听分离。剩余：引入根 `VERSION` 与多语言版本同步脚本、同步 OpenAPI 预生成文档与 `limit`/`after_id`/配置字段、修正 Flutter 默认服务器端口等。

- **现状**：
  - ~~`bin/client/` 仍在仓库但不在 workspace~~（已移除）；`bin/client/` 与 `lib/uchat_client/src/ffi/` 的重复 FFI 清理已完成。
  - 版本号分散：`bin/server/Cargo.toml` 1.0.2、`crate/uchat_model` 0.1.0、`lib/uchat_client` 0.1.0、Flutter `1.0.0+1`、`CHANGELOG.md` 当前有 Unreleased/1.0.0，无根 `VERSION` 或一致性检查。
  - 目录/文档：已随 `aefdbc9` 完成 `doc/api` → `docs/api` 迁移、`README.md`/`CONTRIBUTING.md`/`tools/README.md`/`flutter/uchat_app/README.md`/`CHANGELOG.md` 整理、`config.toml.example` 与配置模型对齐、新增 `.env.example` 并将 `.env` 移出跟踪。仍待做：OpenAPI 预生成文档未更新（缺少 `limit`/`after_id`/新配置）、版本号未统一、旧文档/模板引用需持续校验；`.env` 移出跟踪后需提醒本地保留与轮换任何曾暴露的凭据。
  - 客户端 `docs/architecture.md` 之外，Flutter 默认服务器地址 `http://127.0.0.1:8080` 与服务端默认端口 `25597` 不一致；`intl` 等依赖使用分散。
- **目标**：
  1. 清理/归档历史遗留：删除或迁移 `bin/client`（先确认无用途）；评估移除 `lib/uchat_client/src/ffi` 与无用 `flutter_rust_bridge` 依赖（确认无调用后）。
  2. 引入根 `VERSION` 与版本同步/校验脚本（Cargo workspace/Flutter pubspec/文档/CHANGELOG 一致性），规范发版流程。
  3. 统一文档目录与生成流程：`docs/` 为唯一入口，`docs/api` 由工具生成；修正 README/CONTRIBUTING/flutter README/config 模板/OpenAPI 生成步骤；明确 `.env` 处理（`.env.example` 入库、`.env` 忽略）。
  4. 清理重复/过时依赖与配置默认值（如默认服务器地址与示例保持一致）。
- **涉及文件**：`bin/client/**`、`lib/uchat_client/src/ffi/**`、`lib/uchat_client/Cargo.toml`、`Cargo.toml`、`flutter/uchat_app/{pubspec.yaml,README.md,lib/services/settings_service.dart}`、`README.md`、`CONTRIBUTING.md`、`CHANGELOG.md`、`docs/**`、`tools/apidoc2md.py`、`.gitignore`、新增 `VERSION`/脚本。
- **验收标准**：
  - 无死代码参与构建/无 workspace 外遗留误导目录；依赖无 unused 警告；
  - 版本号单一来源且校验脚本/测试通过；
  - 文档链接/示例配置/README 与代码一致，旧 `doc/` 不再并存；
  - 文档与配置模板整理结果已随 `aefdbc9` 提交；后续代码清理与新文档变更继续按审阅流程执行。

### 4.3 P2 待办

<a id="issue-013"></a>
### ISSUE-013 可观测性、启动健壮性与本地基础设施编排
- **状态**：待办
- **优先级**：P2
- **来源**：第一轮整体检视
- **关联**：`ISSUE-010`、`ISSUE-011`
- **进展（2026-12-27）**：主服务新增 `/healthz`（进程/版本）与 `/readyz`（数据库/会话/缓存），本地实测 200；`Server::new` 改为返回 `anyhow::Result` 去 panic，支持 SIGINT/SIGTERM 优雅关闭；新增请求 ID/耗时日志与管理审计日志；实现本地对象存储后端（`[local].enabled`）及 `/files/{path}` 读取，启动仍支持 MinIO/S3；`docker-compose.yml` 与 `docker/Dockerfile.{server,admin}` 已提供。内存 SessionManager 增加过期清理。
- **现状**：
  - 无 `/healthz`/`/readyz` 或版本/指标端点；日志仅 env_logger 文本，缺请求 ID/用户/会话/耗时等结构化字段；无优雅关闭；配置/启动失败已改为非零退出码，但 Server 初始化内部仍有多处 panic。
  - 默认启动强依赖 Redis + MinIO（`StorageBackend::Minio` 硬编码并在启动时 `test_connection` panic），MinIO 不可用/本地开发未配置时无法启动；`[local]` 配置项存在但本地存储仅注释。
  - 本地开发编排已在 `docker-compose.yml` 补充 PostgreSQL/Redis 与 S3 兼容存储（因 MinIO 上游 2026 年移除公开镜像，暂用社区兼容分支 `pgsty/silo`；服务端启动自动建 bucket）；镜像拉取受网络影响尚未完成；MySQL 与自动迁移尚未编排。
- **目标**：
  1. 增加 `/healthz`（进程存活）与 `/readyz`（DB/Redis/可选对象存储状态）端点；结构化/可关联日志（不输出敏感信息）；优雅关闭处理连接与后台任务；启动失败以非零退出码并给出可操作错误。
  2. 明确并实现存储后端可选策略（如本地存储/禁用 MinIO 的 feature 或配置），让开发/测试可按需启动；为 Redis/DB 提供清晰 feature 配置与错误提示。
  3. 提供 `docker-compose.yml`（或等价脚本）编排 PostgreSQL/MySQL、Redis、MinIO 与初始化步骤；文档注明网络慢时镜像拉取注意事项与不依赖基础设施的测试子集。
- **涉及文件**：`bin/server/src/main.rs`、`bin/server/src/server/mod.rs`、`bin/server/src/storage/**`、`bin/server/src/config/**`、`bin/server/Cargo.toml`、新增 `docker-compose.yml`/脚本、`docs/development.md`。
- **验收标准**：
  - 健康/就绪端点行为可测试；启动失败非零退出且不 panic 崩栈/不泄漏密钥；
  - 可通过配置/feature 选择本地存储或禁用可选组件（至少开发环境）；
  - 按文档用 compose 启动基础设施并执行 smoke 检查（待环境允许时验证，记录结果）。

<a id="issue-014"></a>
### ISSUE-014 Flutter 交互、国际化与功能缺口
- **状态**：待验收
- **优先级**：P2
- **来源**：第一轮整体检视
- **关联**：`ISSUE-008`、`ISSUE-009`、feature-roadmap
- **进展（2026-12-27）**：已修复默认服务器端口为 25597；新增中英文 l10n 资源（`lib/l10n/app_strings.dart`）与持久化语言切换、主题令牌 `lib/theme/app_theme.dart`，主要界面静态文案已接入；启动自动登录并跳转主框架；主界面显示重连/断开/认证失效横幅与前台新消息提醒；资料修改/改密/头像上传增加错误提示与成功反馈并刷新状态；通讯录新增好友申请 Tab、删除好友/查看资料、创建群成员多选、群成员角色管理/改名/踢人；聊天页新增群成员名称映射、媒体消息、编辑/撤回、输入状态、离线队列发送提示与消息实时更新；新增 `lib/models/social_models.dart` 与社交/媒体/可靠性 FFI 封装；- **最新进展**：媒体选择替换为 `file_selector` 原生文件选择器；集成极光 JPush（`jpush_flutter 3.6.4`）并实现 `PushService` 登录注册/重连刷新/退出注销，Rust bridge 新增推送 token FFI，Android/iOS 推送平台配置已补齐；新增 `test/key_paths_test.dart`、`test/push_service_test.dart` 与 `test/log_service_test.dart` 覆盖登录成功/失败、聊天乐观发送与 typing、发送失败恢复输入、长按编辑/撤回、撤回/文件气泡、推送 token 生命周期与日志服务降级；新增个人页“诊断日志”展示脱敏日志尾部；`flutter analyze` 零 issue、`flutter test` 通过（14 个测试）。
- **现状**：
  - `settings_service.dart` 默认服务器地址为 `http://127.0.0.1:8080`，服务端默认端口为 `25597`；设置页提示同样为 8080，用户按默认配置无法连接。
  - 所有界面文案为硬编码中文（`intl` 仅用于日期格式化），无 Flutter l10n 资源与语言切换；主题仅 Material 默认种子色。
  - `ProfileTab` 修改用户名/密码 `try/catch` 不完整（修改用户名未捕获错误、成功后未刷新本地状态/用户名展示；`_avatarPath` 只在 initState 加载）；`ContactsTab` 创建群组只传空成员列表，无法选择成员；`addFriend` 只支持输入 ID，无搜索/详情；无头像上传入口（后端已有 `/user/avatar`）。
  - `ChatScreen` 乐观消息失败不回滚/不提示重试；`_loadMore` 未捕获异常；群聊消息发送者只显示“用户 ID”，无成员名映射；无发送中/失败状态、无消息时间分组；`eventStreamProvider` 只在主框架/聊天页 listen，连接状态与错误无 UI 呈现。
  - 应用启动固定进登录页，未根据本地 session 自动跳转；`clientStateProvider` 是 FutureProvider，登录/资料更新后的缓存刷新路径零散；widget 测试仅校验 `Uchat` 文本。
  - Flutter 3.50.3 将 `package:flutter/material.dart` 标记为 deprecated（建议使用 `material_ui` 包），静态分析产生 12 条 `deprecated_member_use` info；需要决定升级依赖并批量迁移 import，还是固定支持的 Flutter 版本范围。
- **目标**：
  0. 处理 Flutter 3.50 的 `material.dart` 弃用：评估接入 `material_ui` 并迁移 import（或明确固定 Flutter 版本与 `--no-fatal-infos` 策略），并同步锁文件/文档。
  1. 统一默认服务器地址/端口与配置示例（或首次启动引导），修正设置提示；补登录/主框架/聊天错误与加载状态测试。
  2. 建立最小 l10n 结构（中文/英文资源）与主题令牌，逐步替换硬编码文案（遵循架构文档与项目约定）。
  3. 完善核心交互：资料修改/改密错误反馈与状态刷新、头像上传与缓存刷新、创建群选择成员、好友/群详情与成员名称展示、消息发送状态/重试、断线/重连提示、自动登录（联动 `ISSUE-009`）。
  4. 增加 Widget 测试覆盖登录成功/失败、会话列表点击、发送消息乐观/失败、设置服务器地址等关键路径。
- **涉及文件**：`flutter/uchat_app/lib/**`、`flutter/uchat_app/test/**`、`flutter/uchat_app/pubspec.yaml`、必要时 `flutter/uchat_app/rust/src/api.rs` 与 FRB 生成文件。
- **验收标准**：
  - 默认配置下客户端可按文档连接到服务端；关键页面有 widget/单元测试；
  - 中文硬编码迁移有清晰范围与 l10n 资源；错误状态可感知且不丢用户输入；
  - 新增功能与 Rust API/FRB/文档同步，不破坏已有测试。


## 5. 发布与工程化进展（2026-12-30）

- 已建立 v1.0.2 多形态发布：服务端 tarball / `.deb` / curl 一键脚本（systemd、`--uninstall/--purge`）/ Dockerfile；客户端 Linux AppImage、`.deb`、tarball，Windows portable zip/单文件 portable exe/Inno Setup 安装版，Android split-per-abi APK（keystore secrets 可配置）。
- 新增 `.github/workflows/release.yml` 与 `docs/deployment.md` / `docs/release-process.md`；详见 `docs/adr/0005-release-packaging.md`。
