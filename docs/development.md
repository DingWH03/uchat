# Uchat 开发与协作规范

架构与模块边界见 [architecture.md](architecture.md)；活跃问题与优先级见 [iteration-plan.md](iteration-plan.md)；文档索引见 [README.md](README.md)。本文约定本地环境、构建验证、生成文件、Commit 与质量门禁。

> 本文中的分支、CI 与门禁条目为后续建议基线；已落地部分与待建设部分会随 [iteration-plan.md](iteration-plan.md) 更新。当前仓库仍处于早期阶段，不把尚未配置的 CI 写成已验证事实。

## 1. 工具链与环境

### 1.1 版本要求

| 组件 | 要求/当前检视环境 | 说明 |
|------|-------------------|------|
| Rust | edition 2024，始终跟随最新 stable；`rust-toolchain.toml` 固定 `channel = "stable"`，CI 使用 `toolchain: stable`（当前检视为 1.100.0） | 单一根 workspace（含 `flutter/uchat_app/rust`）与单一 `Cargo.lock`；不锁定旧版本 |
| Flutter / Dart | Flutter stable（当前容器 3.50.3 / Dart 3.14.3，`flutter-rust-env:ubuntu24.04-3.50.3`） | 宿主机当前未安装 `flutter`，使用容器执行；CI 使用 `channel: stable` |
| Flutter Rust Bridge | 2.13.0（`pubspec.yaml` 与 `Cargo.toml` 均锁定） | 生成代码与版本必须一致；生成器需要 `cargo-expand`；bridge 在根 workspace 中编译 |
| 数据库 | PostgreSQL（主维护；MySQL feature 冻结兼容） | `bin/server` 通过 feature 选择；PostgreSQL 使用 `.sqlx` 缓存与迁移 v7；MySQL 查询已改为运行时 SQL，仅保持可编译 |
| Redis / MinIO / 本地存储 | 默认启用 Redis 与 MinIO；`[local].enabled=true` 可切换本地文件存储 | `docker-compose.yml` 提供 PostgreSQL/Redis/Silo 本地基础设施 |

**已知环境问题（2026-12-27 检视）：**

- 宿主机 OpenSSL 4.1 会导致 `openssl-sys` 构建失败；容器内 OpenSSL 3.0.13 可正常构建。短期统一使用容器，长期评估将 `reqwest`/`sqlx` 切换到 rustls 或明确工具链要求。
- `utoipa-swagger-ui` 构建脚本会尝试从 GitHub 下载 Swagger UI；受限网络下 `cargo check --workspace`（默认启用 `swagger` feature）会失败。离线检查可先关闭 `swagger`：
  ```bash
  SQLX_OFFLINE=true cargo check --workspace --all-targets \
    --no-default-features --features postgres,session-redis,cache-redis
  ```
- `.sqlx/` 仅包含 PostgreSQL 查询缓存；MySQL 侧查询已改为运行时 `sqlx::query`，离线 `cargo check -p uchat-server --no-default-features --features mysql,session-redis,cache-redis` 可编译验证；MySQL 8.4 已在本地容器实库完成迁移 v1~v7、API 与 `live_e2e` 验证。
- 项目依赖与容器生成器均为 `flutter_rust_bridge 2.13.0`；`flutter_rust_bridge_codegen generate` 首次需要 `cargo-expand`（当前在宿主机 `~/.cargo/bin`，容器内需挂载到 `/home/dev/.cargo/bin`），生成后执行 `flutter analyze`/`flutter test` 验证绑定一致性。
- Flutter UI 已迁移到官方 `material_ui ^1.14.0`（移除对废弃 `package:flutter/material.dart` 的直接依赖），`flutter analyze` 零 issue，`flutter test` 通过；`flutter_localizations` SDK 由 `material_ui` 的 `GlobalMaterialLocalizations.delegates` 提供。
- 本地 `docker-compose.yml` 已验证启动 PostgreSQL/Redis/`pgsty/silo`；服务端启动自动执行版本化迁移，无需先运行 Python 初始化脚本。`tools/init_postgresql.py` / `tools/init_mysql.py` 已改为复用同一批 `bin/server/migrations/**` 文件与 `_uchat_migrations` 记录表。`docker/Dockerfile.server` 与 `docker/Dockerfile.admin` 使用 `rust:latest` 构建（尚未在 CI 中构建）。

### 1.2 容器内常用检查

以下命令在仓库根目录执行（按实际环境替换镜像名；网络慢时先确认镜像与依赖缓存）：

```bash
# 根 workspace Rust 检查（含 Flutter Rust bridge；不启用 swagger，使用 SQLx 离线缓存）
docker run --rm -v "$PWD":/workspace -w /workspace \
  flutter-rust-env:ubuntu24.04-3.50.3 bash -lc \
  'SQLX_OFFLINE=true cargo check --locked --workspace --all-targets --no-default-features --features postgres,session-redis,cache-redis'

# MySQL feature 离线编译检查（无 query! 宏缓存依赖）
docker run --rm -v "$PWD":/workspace -w /workspace \
  flutter-rust-env:ubuntu24.04-3.50.3 bash -lc \
  'SQLX_OFFLINE=true cargo check --locked -p uchat-server --no-default-features --features mysql,session-redis,cache-redis'

# 根 workspace Rust 单元/集成测试（含 uchat_logging、server lib、bridge）
docker run --rm -v "$PWD":/workspace -w /workspace \
  flutter-rust-env:ubuntu24.04-3.50.3 bash -lc \
  'SQLX_OFFLINE=true cargo test --locked --workspace --no-default-features --features postgres,session-redis,cache-redis'

# Rust 文档检查
docker run --rm -v "$PWD":/workspace -w /workspace \
  -e RUSTDOCFLAGS='-D warnings' flutter-rust-env:ubuntu24.04-3.50.3 bash -lc \
  'SQLX_OFFLINE=true cargo doc --locked --workspace --no-deps --no-default-features --features postgres,session-redis,cache-redis'

# Flutter 依赖、静态分析与测试（建议挂载持久 pub-cache 避免每次重下）
docker run --rm -v "$PWD":/workspace -v /tmp/opencode/uchat-pub-cache:/home/dev/.pub-cache \
  -w /workspace/flutter/uchat_app flutter-rust-env:ubuntu24.04-3.50.3 bash -lc \
  'flutter --no-version-check pub get && flutter --no-version-check analyze && flutter --no-version-check test'
```

真实服务端端到端测试（`docker compose up -d` 后启动 server，迁移会自动建表；脚本位于 `lib/uchat_client/tests/live_e2e.rs`，覆盖好友申请、群角色、媒体消息、已读游标、二进制 WS/事件/keyset、编辑撤回补偿、`client_id` 幂等重放与推送 token/离线推送队列，未设置 `UCHAT_LIVE_URL` 时自动跳过）：

```bash
docker run --rm --network host -v "$PWD":/workspace -w /workspace \
  -e UCHAT_LIVE_URL=http://127.0.0.1:25597 \
  flutter-rust-env:ubuntu24.04-3.50.3 bash -lc \
  'SQLX_OFFLINE=true cargo test -p uchat_client --test live_e2e -- --nocapture'
```

注意：

- 容器外直接执行 `cargo check` 可能因本机 OpenSSL 版本失败；`cargo fmt` 不依赖 OpenSSL，可在宿主机执行。
- `cargo fmt --all -- --check`、PostgreSQL/MySQL clippy `-D warnings`、Rust/Flutter 测试、`cargo doc -D warnings`、OpenAPI 文档 diff、Flutter `analyze` 均已纳入通过门禁；`flutter/uchat_app/rust` 属于根 workspace，无需单独执行 bridge 检查。
- 已在本地 Compose（PostgreSQL/Redis/Silo）及真实 PostgreSQL 18.7 / Redis / RustFS(S3) 环境上通过 `live_e2e`（迁移、好友/群管理、媒体上传与公开读取、已读游标、事件、keyset 同步、编辑撤回增量、幂等发送与推送队列/重试）与健康/就绪/管理鉴权实测；MySQL 8.4 容器实例通过迁移 v1~v7、API 与 `live_e2e` 全链路验证；极光 JPush 模式通过 mock 网关验证 Basic 鉴权、registration_id 过滤与 Android/iOS 通知载荷（真实厂商通道需在极光控制台配置密钥后真机验证）。

### 1.3 本地基础设施（Docker Compose）

仓库提供 `docker-compose.yml`（开发/测试用途，包含 PostgreSQL、Redis 与 S3 兼容存储 `pgsty/silo`）：

> 说明：MinIO 上游已于 2026 年移除公开 Docker 镜像（`minio/minio`、`minio/mc` 不可拉取），Compose 中改用社区维护的 API 兼容分支 `pgsty/silo`；服务端启动时会自动创建 bucket 与读取策略，无需单独 init 容器。

```bash
docker compose up -d
docker compose ps
# 清理（含数据卷，慎用）：
# docker compose down -v
```

本地配置示例（写入未跟踪的 `config.toml`，按需修改）：

```toml
[database]
url = "postgresql://uchat:uchat_dev_password@127.0.0.1:5432/uchat"
type = "postgres"

[redis.sessions]
url = "redis://127.0.0.1:6379/0"
[redis.events]
url = "redis://127.0.0.1:6379/1"
[redis.cache]
url = "redis://127.0.0.1:6379/2"

[minio]
endpoint = "http://127.0.0.1:9000"
access_key = "minioadmin"
secret_key = "minioadmin"
bucket = "uchat"
base_url = "http://127.0.0.1:9000"
```

启动基础设施后直接启动服务端即可，迁移会在启动时自动应用（`_uchat_migrations` 记录版本）。Python 脚本复用同一批迁移文件，可用于手工初始化/升级。当前网络较慢时镜像拉取可能耗时，先保证纯代码/单元测试不被阻塞。

### 1.4 配置与初始化

实际配置由 `CONFIG_PATH` 指定（默认 `config.toml`），结构以 `bin/server/src/config/model.rs` 为准：

```toml
[database]
url = "postgresql://user:password@host:5432/uchat"
type = "postgres" # 或 mysql（需启用对应 feature）

[server]
address = "0.0.0.0:25597"
cookie_secure = false       # HTTPS 部署设为 true
session_expire_secs = 7200  # 会话与 Cookie 有效期（秒）

[admin]
# 内部管理 API 监听，仅供 uchat-admin 访问；不要暴露到公网
enabled = true
address = "127.0.0.1:25598"

[redis.sessions]
url = "redis://:password@host:6379/0"

[redis.events]
url = "redis://:password@host:6379/1"

[redis.cache]
url = "redis://:password@host:6379/2"

[minio]
endpoint = "http://minio-host:9000"
access_key = "your_access_key"
secret_key = "your_secret_key"
bucket = "uchat"
base_url = "http://public-access-url:9000"

[local]
# enabled = true 时使用本地文件存储，否则使用 MinIO/S3
enabled = false
storage_dir = "./data"

[log]
# 持久化异步轮转日志；环境变量 UCHAT_LOG_* 可覆盖，RUST_LOG 作为级别回退
level = ""             # 空 = debug 构建 debug / release 构建 info
dir = "logs"           # 空 = 仅控制台
console = true
max_file_bytes = 5242880
max_files = 5
max_age_days = 7
queue_capacity = 2048

[push]
# 可选：离线推送（持久化 outbox + 指数退避重试）
# provider=webhook 使用外部 POST JSON 网关；provider=jpush 使用极光统一推送
enabled = false
provider = "webhook"
# webhook 必填；jpush 留空则使用 https://api.jpush.cn/v3/push
endpoint = "https://push-gateway.example.com/send"
token = ""
timeout_secs = 5
# 仅 provider="jpush" 使用
jpush_app_key = ""
jpush_master_secret = ""
apns_production = false
```

- 真实 `config.toml` 已在 `.gitignore` 中忽略；不要提交真实凭据。当前工作区存在一份带真实凭据的本地 `config.toml`，只用于本机调试，不得进入版本库或日志/文档。
- 日志配置优先级：`UCHAT_LOG_LEVEL`（其次 `RUST_LOG`）、`UCHAT_LOG_DIR`、`UCHAT_LOG_CONSOLE`、`UCHAT_LOG_MAX_BYTES`、`UCHAT_LOG_MAX_FILES`、`UCHAT_LOG_MAX_AGE_DAYS`、`UCHAT_LOG_QUEUE_CAPACITY` 覆盖 `[log]`；`UCHAT_LOG_DIR=/tmp/uchat-logs` 可在测试/容器中隔离日志目录。管理服务 `uchat-admin` 使用同一套环境变量，默认 `logs/uchat-admin.log`。
- Flutter 客户端日志由 bridge 初始化到 `<data_dir>/logs/uchat.log`，个人页“诊断日志”可查看路径与已脱敏日志尾部；排查问题时优先使用该脱敏内容。
- 中国环境推送（可选）：默认 `provider = "webhook"` 可对接自建网关；Android 国内环境推荐设置 `provider = "jpush"` 并填写极光 `jpush_app_key` / `jpush_master_secret`。Flutter 端通过编译期 `--dart-define=JPUSH_APP_KEY=...`（可选 `JPUSH_CHANNEL` / `JPUSH_PRODUCTION`）初始化 JPush；Android 构建可用 `-PJPUSH_APPKEY=...` 或环境变量 `JPUSH_APPKEY` 注入原生占位符，并将包名 `com.uchat.uchat_app` 与极光应用绑定；华为/小米/OPPO/vivo/荣耀等厂商通道与密钥在极光控制台及各厂商后台配置。iOS 需在 Xcode 开启 Push Notifications / Background Modes（Remote notifications）能力并配置 APNs 证书/密钥。
- 初始化数据库：默认由服务端启动自动执行版本化迁移；需要手工初始化/升级时可运行（与启动迁移共用 `bin/server/migrations/**` 与 `_uchat_migrations`）：
  ```bash
  python3 tools/init_postgresql.py   # 需要 psycopg 与 Python 3.11+ tomllib
  python3 tools/init_mysql.py        # 需要 pymysql
  ```
- 服务器启动：
  ```bash
  RUST_LOG=debug cargo run -p uchat-server
  ```
  需要先准备上述数据库、Redis 和 MinIO；当前无配套基础设施时不要求执行这一步。
- 更新 SQLx 离线缓存（当前仅 PostgreSQL；消息增量查询已改为运行时查询，其余 query! 仍需缓存）：
  ```bash
  SQLX_OFFLINE=false DATABASE_URL="postgresql://..." \
    cargo sqlx prepare --workspace -- \
      --no-default-features --features postgres,swagger,session-redis,cache-redis -p uchat-server
  ```

## 2. 代码结构与修改边界

- `crate/uchat_model`：服务端与客户端共享的数据模型、REST DTO、二进制帧、事件结构。修改协议/模型时，同时检查服务端、客户端与 Flutter FRB 生成文件。
- `crate/uchat_logging`：前后端共享日志 crate（异步写队列、轮转、保留清理、脱敏尾部、panic hook、环境变量配置）；服务端/管理服务/bridge 共用，修改后需跑 `cargo test -p uchat_logging`。
- `lib/uchat_client`：客户端业务核心，负责 HTTP API、WebSocket、同步、SQLite 存储与本地状态。业务状态和持久化放在 Rust 侧；Flutter 只做展示与交互。
- `flutter/uchat_app/rust_builder`：cargokit 构建插件，在 Flutter Linux/Windows/Android release 构建时自动编译 `uchat_app_native` 并打包动态库。
- `flutter/uchat_app/rust`：FRB 桥接层（根 workspace 成员），负责客户端单例、DTO 映射、事件流与日志初始化/诊断 API；使用匹配的 `flutter_rust_bridge_codegen 2.13.0` 生成绑定。
- `bin/server`：axum 主服务，lib `uchat_server`（模块复用/集成测试）+ 薄 `main.rs`（参数、配置、日志、退出码）。路由在 `server/route/`，请求处理在 `api/handler/`，业务编排在 `api/request/` 与 `api/manager/`，数据层在 `db/`；同时监听公网 API（不挂载管理路由）与内部管理 API（`[admin].address`）。
- `bin/admin`：独立管理服务 `uchat-admin`（axum），提供 `admin/` 静态面板并同源代理白名单 `/auth/*` 与 `/manager/**` 到主服务内部管理监听；支持 `UCHAT_ADMIN_LISTEN`、`UCHAT_ADMIN_UPSTREAM`。
- `admin/`：独立 Web 管理面板静态资源（原生 HTML/CSS/JS，`/admin/`），修改后重新编译 `uchat-admin` 生效；无 Node 构建步骤。详细说明见 `admin/README.md`。管理路由由统一管理员鉴权中间件保护并记录审计日志。
- `flutter/uchat_app/lib`：Flutter UI、Riverpod providers、repository、service、widget；`src/rust/` 为生成绑定，不手改。
- `docs/`：工程文档；`docs/api/` 为 OpenAPI 生成文档；`docs/adr/` 为架构决策记录。
- 已清理历史遗留的 `bin/client`、`lib/uchat_client/src/ffi` 与未使用状态模型，不再保留未加入 workspace 的客户端目录。

## 3. 生成文件与工具

1. **FRB 绑定**（修改 `flutter/uchat_app/rust/src/api.rs` 等后）：
   ```bash
   cd flutter/uchat_app
   flutter pub get
   flutter_rust_bridge_codegen generate
   ```
   生成器需要 `cargo-expand`；容器内可将宿主 `~/.cargo/bin/cargo-expand` 挂载到 `/home/dev/.cargo/bin` 并设置 `CARGO_NET_OFFLINE=true`。bridge 已并入根 workspace，生成后必须执行 `python3 tools/fix_frb_loader.py --fix` 修正 FRB 2.13 在虚拟 workspace 中退化的 `stem: UNKNOWN`，再执行 `cargo fmt --all`、`flutter analyze`/`flutter test` 并确认根 `Cargo.lock` 同步；CI 会用 `python3 tools/fix_frb_loader.py` 校验。

2. **OpenAPI 文档**：
   - 服务端启用 `swagger` feature 运行时提供 `/swagger` 与 `/api-docs/openapi.json`；预生成 JSON/Markdown 位于 `docs/api/`。
   - `tools/apidoc2md.py` 将 `docs/api/openapi.json` 转为 `docs/api/openapi.md`（在仓库根目录执行 `python3 tools/apidoc2md.py`）。
   - 预生成 OpenAPI 文档同步流程见 `tools/README.md`；新增接口建议补充 `#[utoipa::path]` 后重新生成。

3. **SQLx 离线缓存**：见 1.3；修改 PostgreSQL `query!` 查询后必须更新 `.sqlx/` 并在离线模式下验证；MySQL 全部使用运行时查询，无需 SQLx 缓存。

4. **管理面板服务**：修改 `admin/index.html`、`admin/style.css`、`admin/app.js` 后重新编译 `uchat-admin`（`bin/admin` 使用 `include_str!` 内嵌）；可用 `node --check admin/app.js` 做语法检查。本地分别启动主服务与管理服务后访问 `http://127.0.0.1:25600/admin/` 验证登录与管理 API 调用；公网端口（25597）不应能访问 `/manager`、`/admin`。无需 npm/构建链。

5. **管理服务运行**（需主服务启用 `[admin]` 内部监听）：
   ```bash
   # 主服务
   RUST_LOG=info cargo run -p uchat-server --no-default-features --features postgres,session-redis,cache-redis
   # 独立管理服务（默认监听 127.0.0.1:25600，上游 http://127.0.0.1:25598）
   UCHAT_ADMIN_LISTEN=127.0.0.1:25600 \
   UCHAT_ADMIN_UPSTREAM=http://127.0.0.1:25598 \
   RUST_LOG=info cargo run -p uchat-admin
   ```

4. **数据库迁移**：`bin/server/migrations/postgres` 与 `migrations/mysql` 为版本化迁移源；修改表结构时新增递增版本 SQL，服务端启动自动应用，`tools/init_*.py` 复用同一批文件。`tools/check_version.py`（可加 `vX.Y.Z` 参数）校验根 `VERSION` 与各 package/pubspec 版本一致；CI 定义见 `.github/workflows/ci.yml`。
5. **发布打包**：`deploy/install-server.sh`、`packaging/server/`（tarball/deb）、`packaging/linux/`（tarball/deb/AppImage）、`packaging/windows/`（zip/portable exe/Inno Setup）、`packaging/android/collect-apks.sh`；`.github/workflows/release.yml` 在 `v*` tag 触发，版本/Changelog/资产校验详见 [release-process.md](release-process.md)。

## 4. 分支、提交与协作约定

> 当前仓库历史直接在 `master` 上提交，尚无强制分支保护；以下为建议基线，待维护者确认后在 CI/仓库设置中启用。

### 4.1 分支模型（建议）

| 分支 | 用途 |
|------|------|
| `master` | 可发布/可演示主干，保持可构建 |
| `feature/*` / `fix/*` / `chore/*` / `docs/*` | 从 `master` 拉出，小步提交，完成后合入主干 |
| `v*` Tag | 里程碑版本标记；版本号唯一来源为根 `VERSION`，由 `tools/check_version.py` 校验 |

### 4.2 Commit 格式

采用 Conventional Commits：

```text
<type>(<scope>): <subject>

[optional body]
```

- `type`：`feat`、`fix`、`refactor`、`perf`、`docs`、`test`、`chore`、`ci`、`style`。
- `scope`：`server`、`client`、`model`、`flutter`、`docs`、`ci`、`auth`、`message` 等。
- subject 简洁说明意图，不加句号；中文或英文均可，同一次提交保持一致。
- 一个 commit 只做一类事：功能、修复、生成文件、格式化和文档尽量分开；禁止提交密钥、token、真实配置。
- 生成文件（`frb_generated.*`、`lib/src/rust/**`）与对应的 API 改动放在同一功能提交；不要手改生成文件。
- 当前历史示例：
  - `feat(server): 消息增量分页支持 limit 并登录下发 Cookie`
  - `feat(client): 接入本地 SQLite 缓存、同步事件与 Flutter 界面重构`

### 4.3 方案拍板与提交节奏

- 用户只要求评估/梳理时：只读分析，不改代码、不提交。
- 用户要求先审阅文档时：文档保持未提交，待确认后提交。
- 用户明确要求提交时再提交；不自行 push、打 tag 或重写已推送历史。
- 大改动先更新 `docs/adr/`（Proposed）与 `docs/iteration-plan.md`，实现后同步架构文档与 `CHANGELOG.md`。
- 涉及数据库、协议、认证或本地存储格式的改动必须补对应测试，并说明无法验证的环境限制。

## 5. 质量门禁（目标与实际）

### 5.1 当前实际可用检查

```bash
# 仓库根
cargo fmt --all -- --check
SQLX_OFFLINE=true cargo clippy --locked --workspace --all-targets \
  --no-default-features --features postgres,session-redis,cache-redis -- -D warnings
SQLX_OFFLINE=true cargo clippy --locked -p uchat-server --all-targets \
  --no-default-features --features mysql,session-redis,cache-redis -- -D warnings
SQLX_OFFLINE=true cargo test --locked --workspace \
  --no-default-features --features postgres,session-redis,cache-redis
RUSTDOCFLAGS="-D warnings" cargo doc --locked --workspace --no-deps \
  --no-default-features --features postgres,session-redis,cache-redis
# Flutter 侧 Rust bridge（在 flutter/uchat_app/rust 目录）
cargo check --all-targets
# Flutter（容器内，在 flutter/uchat_app 目录）
flutter pub get && flutter analyze && flutter test
```

### 5.2 CI 与分阶段门禁

`.github/workflows/ci.yml` 已配置并通过本地等价验证：

- 版本一致性 `python3 tools/check_version.py`
- `cargo fmt --all -- --check`
- PostgreSQL workspace `cargo check` / `cargo test` / `cargo clippy -- -D warnings`（`SQLX_OFFLINE=true`、`--locked`）
- 性能基线：`k6 run tools/loadtest/http.js` / `ws.js`（见 `tools/loadtest/README.md`），配合内部管理监听 `GET /metrics` 观察请求延迟、WS 连接、广播与推送积压
- 升级与备份演练：`./tools/upgrade_drill.sh`（Docker PostgreSQL v1.0.2 -> v1.1.0 升级，迁移 v1~v13）；`deploy/backup.sh` + `deploy/restore.sh` 见 `docs/backup-restore.md`
- MySQL feature `cargo check` 与 `cargo clippy -- -D warnings`（`--locked`）
- `cargo doc --locked --workspace --no-deps`（`RUSTDOCFLAGS=-D warnings`）
- `node --check admin/app.js` 与 `tools/admin_browser_e2e.mjs`
- Flutter stable `pub get --enforce-lockfile` / `flutter analyze` / `flutter test`（含关键路径/widget/日志与推送测试）
- `python3 tools/fix_frb_loader.py`（校验 FRB loader stem 与代码生成版本）
- OpenAPI 文档一致性：`cargo run --locked -p uchat-server --no-default-features --features postgres -- --print-openapi` 与 `docs/api/openapi.json` 做 `diff`
- 工程配置：`clippy.toml`、`.editorconfig`、`.gitattributes`、`.cargo/audit.toml`、dependabot、Issue/PR 模板、`SECURITY.md`/`SUPPORT.md`

浏览器 E2E `tools/admin_browser_e2e.mjs` 需要真实 Chrome 与已启动服务/管理员账号，作为本地或独立集成任务执行，说明见 `tools/README.md`。

## 6. 安全与文档纪律

- 不在日志、错误响应、文档或提交中出现真实密码、连接串、私钥、session 或 token；示例配置只用占位符。
- 用户输入校验、认证/授权、上传限制与错误脱敏属于功能的一部分，不是可选项。
- 修改行为时同步：本目录相关文档、`docs/architecture.md`、`CHANGELOG.md`（用户可见变更）、必要时新增 ADR。
- 文档中的路径使用仓库相对路径；不写个人绝对路径；验证结论区分“已运行通过”与“未验证/环境受限”。
