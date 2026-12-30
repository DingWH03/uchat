# ADR-0001: Rust 共享模型/客户端核心与 Flutter UI 边界

- 状态：Accepted
- 日期：2026-12-27
- 相关文档/代码：`Cargo.toml`、`crate/uchat_model/`、`lib/uchat_client/`、`bin/server/`、`flutter/uchat_app/`、`docs/architecture.md`

## 背景

项目希望同时提供 Rust 服务端与跨平台 Flutter 客户端，并复用协议/数据模型；早期仓库中服务端、客户端与 Flutter 之间的职责边界和目录约定尚未文档化，存在遗留 `bin/client`、重复 FFI 模块和两套 Cargo workspace 锁文件等情况。

## 决策

采用当前 monorepo 分层作为基线：

- `crate/uchat_model`：共享数据模型、REST DTO、WebSocket 帧/消息与事件模型、管理端模型；可作为纯模型 crate 被服务端与客户端共同依赖。
- `lib/uchat_client`：Rust 客户端业务核心，负责 HTTP API/Cookie、WebSocket、同步、本地状态与 SQLite 持久化；业务状态与重活在 Rust，不复制到 Dart。
- `flutter/uchat_app/rust`：独立 FRB 桥接 crate，通过 `flutter_rust_bridge` 2.13.0 向 Dart 暴露客户端操作、DTO 与事件流；生成文件由工具管理。
- `flutter/uchat_app/lib`：Flutter UI 与交互层，通过 Riverpod 管理界面状态，通过 repository 调用 FRB。
- `bin/server`：axum 服务端，按 route → handler → request/manager → db/session/cache/storage 分层；支持 PostgreSQL/MySQL（feature 选择）与 Redis/内存 session/cache。
- `docs/` 作为工程文档唯一入口（API 生成文档迁入 `docs/api/`），`docs/adr/` 记录难以回退的架构决策。

## 后果

### 正面

- 服务端与客户端共享协议模型，避免字段漂移；Rust 侧可独立编写模型/编解码/存储测试。
- Flutter 只负责界面与交互，业务状态集中在 Rust 客户端核心，便于后续桌面/移动端复用。
- 文档、ADR 与计划集中管理，问题可追踪。

### 代价/风险

- 服务端与 FRB 桥接最初各自有独立 Cargo workspace 与 `Cargo.lock`，依赖更新需分别验证；2026-12-30 起按 ADR-0004 `flutter/uchat_app/rust` 已并入根 workspace，统一使用根 `Cargo.lock`（历史验证记录保留）。
- 生成文件（FRB）与手写代码的边界需要严格纪律，任何 API 变更都要重新生成并提交两侧绑定。
- 当前 `lib/uchat_client/src/ffi/` 与 Flutter bridge 存在重复 FFI 封装的历史遗留，需要后续清理（`ISSUE-012`）。

### 缓解

- 修改 `flutter/uchat_app/rust/src/api.rs` 后固定运行 FRB 生成流程；CI 增加生成一致性检查（后续）。
- 清理历史遗留前先确认无调用方；计划条目中逐项登记。

## 备选方案

| 方案 | 放弃原因 |
|------|----------|
| Flutter 直接调用 HTTP/WebSocket，Rust 只做服务端 | 违背项目“Rust 核心 + Flutter UI”的实践，业务逻辑/本地缓存会在 Dart 重复实现 |
| 将客户端核心合并进 Flutter 插件的单一 crate | 难以脱离 Flutter 做纯 Rust 单元测试与复用，且混淆业务与桥接层 |

## 验证

- 当前基线构建：根 workspace 在容器内以 `SQLX_OFFLINE=true`、关闭 swagger 时 `cargo check` 通过；`flutter/uchat_app/rust` `cargo check` 通过（2026-12-27 检视）。
- 后续：Flutter 侧 Rust 边界变更需同步跑 FRB 生成、`flutter analyze`、`flutter test`。
