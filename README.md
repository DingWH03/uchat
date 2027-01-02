# Uchat

Uchat 是一个实时通讯项目：服务端使用 Rust + axum，客户端核心与协议模型使用 Rust，桌面/移动界面使用 Flutter，并通过 `flutter_rust_bridge` 调用 Rust 客户端核心。

> 当前处于早期开发阶段。已知问题与后续计划见 [docs/iteration-plan.md](docs/iteration-plan.md)，架构说明见 [docs/architecture.md](docs/architecture.md)。

## 主要能力（当前代码）

- REST 用户/好友/群组/消息接口：好友申请/同意/拒绝/删除、群主/管理员角色与改名/踢人、群成员详情
- 媒体消息：图片/文件/视频/音频上传与发送（`/message/media`，25 MiB 上限、分块上传/进度/取消、缩略图与视频封面、孤儿媒体清理）；二进制 WebSocket 帧携带 `message_type`
- 消息与群组：引用回复、群聊 @提及、消息转发/表情回应/收藏/置顶、会话内与全局服务端搜索、消息导出与保留期归档、本地消息搜索、群成员/角色、入群审批、群公告、群文件（含删除）、成员/全员禁言
- 多端与通知：设备会话列表与远程下线、推送开关/分类开关/静默时段/免打扰与按会话静音（推送入队前过滤）、推送死信管理 API、审计日志、媒体预签名直传（MinIO/S3，本地存储自动回退）
- 消息可靠性：ACK/Error 回执、`(sender_id, client_id)` 服务端幂等、SQLite 文本与媒体离线 outbox 队列（重连自动补发）、消息编辑/撤回与 `/message/changes` 离线增量补偿、输入状态、持久化离线推送队列（设备 token + 指数退避重试，支持通用 Webhook 与极光 JPush 统一推送）与前台提醒
- 服务端已读游标（`/message/read`）与跨实例事件/消息广播（Redis Pub/Sub）；在线状态区分登录会话与活跃 WebSocket 连接（`ws_online:*`）
- WebSocket 统一二进制帧、rustls `ws/wss`、客户端自动重连与增量补偿；事件带 `actor_user_id` 并驱动在线状态
- 数据层支持 PostgreSQL 或 MySQL（Cargo feature 选择）；启动自动执行版本化迁移（PostgreSQL v1~v13 / MySQL 冻结在 v1~v7，含消息幂等/变更、推送 outbox/多实例租约、回复/提及/群公告字段），当前仅维护 PostgreSQL 并已验证；历史 MySQL 8.4 验证保留
- 会话与缓存支持 Redis 或内存实现；登录失败限速支持 Redis 共享计数（多实例）或内存降级；对象存储支持 MinIO/S3 或本地文件存储
- Rust 客户端核心：启动自动登录、HTTP/WS、AES-256-GCM 加密会话文件（旧 SQLite 明文会话自动迁移）、SQLite `user_version` 迁移（v5：媒体 outbox、消息变更游标、回复/提及元数据、本地表情回应）、消息编辑/撤回离线补偿、异步阻塞隔离、头像安全缓存
- Flutter 应用（`material_ui` + 中英文 i18n）：登录/注册、自动登录、会话（统一搜索与 `+` 聚合菜单）、通讯录（新的朋友/添加好友/我的群聊/加入群聊/好友列表搜索分组）、独立好友资料与群资料/群成员/群文件/入群审批页面、聊天（文本/媒体/编辑撤回/输入状态/错误提示/群成员名/原生文件选择器/更多菜单）、统一搜索页、个人页分组设置（资料编辑/账号安全/设备管理/通知设置/收藏/诊断/关于）、重连状态横幅、服务器设置与语言切换；关键路径 widget 测试覆盖登录、聊天、好友申请、加好友/加群、搜索与更多菜单
- 独立 Web 管理面板（`admin/` + `bin/admin` Rust 服务，内网 `/admin/` 访问）：管理员鉴权中间件、在线会话、用户/好友/私聊/群聊消息管理；管理 API 独立内部监听
- 工程与可观测性：共享 `crate/uchat_logging` 异步轮转日志（服务端 `[log]` 配置 + 管理服务 + Flutter Rust bridge）、panic hook、`UCHAT_LOG_*`/`RUST_LOG` 覆盖、脱敏日志尾诊断；Flutter 个人页“诊断日志”查看路径与脱敏尾部
- 运维基础：主服务 `/healthz`、`/readyz`、内部管理监听 `/metrics`（Prometheus）、请求/管理审计日志、优雅关闭、推送死信表、`deploy/backup.sh`/`restore.sh` 备份恢复、Prometheus 告警/Grafana 仪表盘、Docker 升级与备份演练脚本；管理服务与主服务 Dockerfile；统一根 workspace（含 Flutter bridge，单 `Cargo.lock`）与 CI 文档/OpenAPI/锁文件校验

## 仓库结构

```text
.
├── admin/                      # 独立 Web 管理面板（原生 HTML/CSS/JS，由 uchat-admin 内嵌）
├── bin/
│   ├── server/                 # 主服务端（axum：公网 API + 内部管理 API 监听）
│   └── admin/                  # 独立管理面板服务（uchat-admin：静态面板 + 同源 API 代理）
├── crate/
│   ├── uchat_model/            # 共享模型、REST DTO、二进制帧、事件定义
│   └── uchat_logging/          # 前后端共享异步轮转日志与诊断脱敏
├── lib/
│   └── uchat_client/           # Rust 客户端核心（HTTP/WS/同步/SQLite）
├── flutter/
│   └── uchat_app/              # Flutter 应用；rust/ 为根 workspace 成员（共享 Cargo.lock）
├── docs/                       # 工程文档、ADR、API 文档与迭代计划
├── deploy/                     # 安装/卸载、备份恢复脚本与监控配置
├── packaging/                  # 服务端 deb/tarball、客户端 Linux/Windows/Android 打包
├── tools/                      # 数据库初始化、版本/OpenAPI、发布资产与 E2E 工具
├── .sqlx/                      # SQLx 离线查询缓存（当前为 PostgreSQL）
├── Cargo.toml / Cargo.lock     # 根 workspace（含 Flutter Rust bridge，单锁文件）
├── clippy.toml / .editorconfig / .gitattributes / .cargo/audit.toml
├── config.toml.example         # 服务端配置模板（含 [log]/[push]）
├── .env.example                # 环境变量模板
└── CHANGELOG.md / CONTRIBUTING.md / SECURITY.md / SUPPORT.md / LICENSE
```

## 快速开始

### 依赖环境

- Rust edition 2024，始终跟随最新 stable（`rust-toolchain.toml` 为 `channel = "stable"`，CI 安装最新 stable）
- Flutter stable（当前容器为 3.50.3 / Dart 3.14.3）与 `flutter_rust_bridge` 2.13.0（用于构建客户端）
- PostgreSQL（当前主维护；MySQL feature 冻结保留）
- Redis（默认 feature 启用）
- S3 兼容对象存储（默认）或本地文件存储（`[local].enabled = true`）；本地开发 compose 使用社区兼容分支 `pgsty/silo` 替代已下架的 MinIO 镜像
- Python 3.11+（运行数据库初始化脚本）

当前宿主机可直接使用 Docker 镜像进行 Rust/Flutter 构建，例如 `flutter-rust-env:ubuntu24.04-3.50.3`；具体容器命令与已知环境限制（OpenSSL 版本、swagger 下载、SQLx 离线缓存）见 [docs/development.md](docs/development.md)。

### 配置

复制模板并填写真实环境信息（不要提交真实配置）：

```bash
cp config.toml.example config.toml
cp .env.example .env
```

- `config.toml.example` 包含完整的 `[database]`、`[server]`、`[admin]`、`[redis.sessions/events/cache]`、`[minio]`、`[local]`、`[push]`、`[log]` 配置项；`[local].enabled = true` 时使用本地存储（文件通过 `/files/{path}` 提供下载）；`[push].provider` 可选 `webhook`（自建网关）或 `jpush`（极光统一推送），客户端通过 `POST /push/token` 注册 `jpush` registration_id。
- 默认配置读取路径为 `config.toml`，可用环境变量 `CONFIG_PATH` 覆盖。
- 日志默认写入 `logs/uchat-server.log`（管理服务为 `logs/uchat-admin.log`），可用 `UCHAT_LOG_DIR` / `UCHAT_LOG_LEVEL` / `UCHAT_LOG_CONSOLE` / `UCHAT_LOG_MAX_BYTES` / `UCHAT_LOG_MAX_FILES` / `UCHAT_LOG_MAX_AGE_DAYS` 覆盖；`RUST_LOG` 仍可作为级别回退。
- `.env` 仅保存 `CONFIG_PATH` 与 `RUST_LOG` 等非敏感项；真实密码只放在未跟踪的 `config.toml` 或部署环境中。

### 初始化数据库

服务端启动时会自动执行 `bin/server/migrations/{postgres,mysql}` 下的版本化迁移（记录在 `_uchat_migrations` 表）：空库自动建表，已有旧库自动升级（含好友申请表、群角色列、已读游标、消息幂等/编辑撤回、回复/提及/群公告、推送 outbox/token/租约与死信表）。`tools/init_postgresql.py` / `tools/init_mysql.py` 现在直接复用同一批迁移文件与记录表，不再维护独立 DDL；详见 [tools/README.md](tools/README.md)。

### 启动服务端

```bash
RUST_LOG=debug cargo run -p uchat-server
```

服务端默认监听配置中的 `server.address`（模板为 `0.0.0.0:25597`），并在 `[admin].address`（模板为 `127.0.0.1:25598`）提供仅内部可访问的管理 API；公网端口不挂载 `/manager/**` 与 `/admin/**`。启动前请确保数据库、Redis 与 MinIO 均可用。

### 启动管理面板服务

管理面板是独立的 Rust 服务 `bin/admin`，默认监听 `127.0.0.1:25600`，通过同源代理访问内部管理 API（`docker/Dockerfile.admin` 提供镜像构建）：

```bash
UCHAT_ADMIN_LISTEN=127.0.0.1:25600 \
UCHAT_ADMIN_UPSTREAM=http://127.0.0.1:25598 \
RUST_LOG=info cargo run -p uchat-admin
```

浏览器打开 `http://127.0.0.1:25600/admin/`，使用管理员账号登录。部署时请将管理服务与内部管理端口限制在内网/回环/VPN 后（详见 [admin/README.md](admin/README.md) 与 ADR-0003）。

### 部署服务端与安装客户端

当前版本提供多种发布方式：

- 服务端：`.deb`（`uchat-server_<version>-1_amd64.deb`）、`curl` 一键安装脚本（`deploy/install-server.sh`，含 systemd 单元、`--uninstall/--purge`）、便携 tarball、GHCR Docker 镜像（`ghcr.io/dingwh03/uchat-server`）与 Compose 部署。快速步骤见 [docs/deployment.md](docs/deployment.md)，极详细生产部署 Wiki（Docker、复用 PostgreSQL/Redis/RustFS、OpenResty/1Panel 证书、HTTPS/WSS、备份升级与排障）见 [docs/wiki/deployment.md](docs/wiki/deployment.md)。
- 客户端：Linux AppImage / `.deb` / tarball；Windows portable zip / 单文件 portable exe / Inno Setup 安装版；Android split-per-abi APK。客户端命名、构建与真机/Jpush 配置见 [docs/deployment.md](docs/deployment.md) 与 [flutter/uchat_app/README.md](flutter/uchat_app/README.md)。
- 维护者发布流程、tag/secrets 与资产校验见 [docs/release-process.md](docs/release-process.md)。

### 构建 / 运行 Flutter 应用

```bash
cd flutter/uchat_app
flutter pub get
flutter run -d linux    # 或目标平台
```

- 修改 `flutter/uchat_app/rust/src/api.rs` 等 FRB 契约后，使用 `flutter_rust_bridge_codegen generate`（当前锁定 2.13.0，首次需 cargo-expand）重新生成 Rust/Dart 绑定；生成后执行 `flutter analyze` 与 `flutter test`。工具链与容器说明见 [docs/development.md](docs/development.md)。
- 客户端默认服务器地址为 `http://127.0.0.1:25597`，与 `config.toml.example` 默认端口一致；可在设置页修改。应用启动时会使用本地保存的会话自动恢复登录（失效会话自动清理）。

## API 文档

服务端启用 `swagger` feature 运行时提供：

- Swagger UI：`/swagger`
- OpenAPI JSON：`/api-docs/openapi.json`
- 管理面板：由独立 `uchat-admin` 服务提供 `http://<admin-host>:25600/admin/`（需管理员账号登录；说明见 [admin/README.md](admin/README.md)）

仓库内预生成的离线文档位于：

- [docs/api/openapi.json](docs/api/openapi.json)
- [docs/api/openapi.md](docs/api/openapi.md)

`tools/apidoc2md.py` 可将 `docs/api/openapi.json` 转换为 Markdown（在仓库根目录执行）。修改接口后请同步更新预生成文档（流程后续纳入检查，见 `ISSUE-011`）。

## 文档与贡献

- 文档总索引：[docs/README.md](docs/README.md)
- Wiki 首页：[docs/wiki/README.md](docs/wiki/README.md)
- 详细部署 Wiki：[docs/wiki/deployment.md](docs/wiki/deployment.md)
- 用户使用手册 Wiki：[docs/wiki/user-guide.md](docs/wiki/user-guide.md)
- 版本管理与兼容策略：[docs/wiki/versioning.md](docs/wiki/versioning.md)
- 架构说明：[docs/architecture.md](docs/architecture.md)
- 开发规范：[docs/development.md](docs/development.md)
- 迭代计划与问题：[docs/iteration-plan.md](docs/iteration-plan.md)
- 后续改进方向：[docs/improvement-directions.md](docs/improvement-directions.md)
- 当前迭代计划（已完成）：[docs/next-iteration-plan.md](docs/next-iteration-plan.md)
- 运维与监控：[docs/operations.md](docs/operations.md)
- 备份与恢复：[docs/backup-restore.md](docs/backup-restore.md)
- v1.0.3 真机/打包检查清单：[docs/real-device-checklist.md](docs/real-device-checklist.md)
- v1.0.3 迭代记录：[docs/v1.0.3-plan.md](docs/v1.0.3-plan.md)
- v1.0.4 迭代记录：[docs/v1.0.4-plan.md](docs/v1.0.4-plan.md)
- v1.0.5 迭代记录：[docs/v1.0.5-plan.md](docs/v1.0.5-plan.md)
- 贡献指南：[CONTRIBUTING.md](CONTRIBUTING.md)

欢迎提 PR、Issue！

## License

本项目采用 GPL-V3 License - 详见 [LICENSE](LICENSE)。
