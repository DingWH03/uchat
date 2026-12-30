# ADR-0004: 统一 Workspace、共享日志与前后端诊断

- 状态：Accepted
- 日期：2026-12-30
- 相关文档/代码：`crate/uchat_logging/`、`Cargo.toml`、`bin/server/src/{lib.rs,main.rs}`、`bin/admin/src/main.rs`、`flutter/uchat_app/rust/src/api.rs`、`lib/uchat_client/`、`flutter/uchat_app/lib/services/log_service.dart`、`docs/architecture.md`、`docs/development.md`

## 背景

1. 服务端与客户端此前只通过 `log` 宏输出日志：服务端/管理服务使用同步 `env_logger`，Flutter Rust bridge 没有初始化全局 logger，客户端日志实际丢失；缺少持久化、轮转、保留天数、脱敏诊断与非阻塞写队列。
2. 工作区分为根 workspace 与 `flutter/uchat_app/rust` 独立 workspace，存在两份 `Cargo.lock`；新增依赖、版本校验、fmt/clippy/测试需要双份命令，工程一致性成本高。
3. `bin/server` 只有二进制入口，模块无法被集成测试或工具复用；工程级配置（clippy/editorconfig、issue/PR 模板、安全文档、dependabot、文档与 OpenAPI 校验）也较零散。

## 决策

1. **新增共享 crate `crate/uchat_logging`**（包名 `uchat_logging`）：实现非阻塞有界队列、后台批量写入、按大小轮转、文件数量/天数清理、控制台镜像、panic hook、常见密钥脱敏、有界日志尾部读取与 `UCHAT_LOG_*` 环境变量配置（保留 `RUST_LOG` 级别回退）。服务端、管理服务与 Flutter 桥接共享同一实现。
2. **服务端接入**：`bin/server` 新增库目标 `uchat_server`（`src/lib.rs`），`main.rs` 仅负责参数、配置、日志初始化、启动与退出；新增 `[log]` 配置段（`LoggingConfig`），环境变量可覆盖。`uchat-admin` 同样使用 `uchat_logging`，并改为无 panic 配置解析 + 优雅关闭。
3. **Flutter 桥接与前端诊断**：`flutter/uchat_app/rust` 并入根 workspace，删除独立 `Cargo.lock`；在 `init_client`/`reset_client` 时初始化持久化日志（`<data_dir>/logs/uchat.log`），通过 FRB 暴露 `log_message`、`diagnostics_log_path`、`diagnostics_log_tail`。Flutter 新增 `LogService`，转发 UI/异常日志并在个人页“诊断日志”中查看脱敏日志路径与尾部。
4. **统一工程基线**：根 workspace 覆盖服务端、管理服务、模型、客户端核心、日志 crate 与 Flutter Rust bridge；新增 `clippy.toml`、`.editorconfig`、`.gitattributes`、`.cargo/audit.toml`、dependabot、Issue/PR 模板、`SECURITY.md`、`SUPPORT.md`；CI 使用 `--locked`，增加 `cargo doc -D warnings`、OpenAPI 文档一致性校验和 Flutter `pub get --enforce-lockfile`。

## 备选方案

| 方案 | 优点 | 缺点/风险 |
|------|------|-----------|
| A. 共享 `uchat_logging` + 统一 workspace（采用） | 前后端行为一致；单锁文件；诊断/脱敏可复用；与 rsTerminal 的工程模式一致 | Rust bridge 与根依赖版本需要统一；日志初始化需进程内单例语义 |
| B. 前后端各维护日志实现 | 独立演进 | 行为/轮转/脱敏漂移；客户端仍需自行桥接诊断能力 |
| C. 引入 `tracing`/`tracing-subscriber` 生态 | 结构化 span 能力更强 | 依赖与迁移成本更高；当前项目规模不需要完整 span 管线，保留 `log` 门面便于替换 |

## 后果

### 正面

- 前后端日志统一落盘、轮转与按大小/数量/天数清理；UI 异常、网络重连、服务端请求/迁移等都进入同一日志体系。
- 诊断日志在读取时做凭据脱敏，便于用户反馈问题而不泄露 token/密码/私钥。
- 单 workspace 后 `cargo fmt/clippy/check/test/doc` 与版本校验覆盖全部 Rust crate，减少双锁漂移。

### 代价与约束

- 日志 crate 初始化是进程级单例；测试/多客户端场景中后初始化的目录不会改变首个目录，测试应显式使用临时目录或直接测试内部 sink。
- 写队列满时会丢弃并记录 dropped 计数；高吞吐场景需要调大 `queue_capacity`/`max_file_bytes` 或外部采集。
- 脱敏正则覆盖常见 `key=value`/Authorization/私钥格式，但不应把真实密钥主动写入日志；凭据轮换仍是泄露后的必要动作。
- Flutter 端原生 SDK/真实移动设备上的日志与推送未在本轮真机验证；Linux/单元测试验证桥接生成与 Flutter 行为。

## 验证

- `cargo test -p uchat_logging`：级别解析、配置路径、轮转/保留、格式、脱敏尾部、全局 logger 幂等落盘。
- `cargo fmt --all -- --check`、PostgreSQL/MySQL `cargo clippy --locked ... -D warnings`、`cargo test --locked --workspace ...`、`RUSTDOCFLAGS=-D warnings cargo doc --locked ...`、OpenAPI diff、Flutter `analyze`/`test`。
- 本地启动 `uchat-server`（配置 `[log]`）与 `uchat-admin`（`UCHAT_LOG_DIR`）验证日志文件创建、停止时优雅退出日志；`uchat-server --print-openapi` 仍只输出 JSON。
