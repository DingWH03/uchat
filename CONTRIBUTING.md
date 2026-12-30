# Contributing Guide

欢迎你为本项目贡献代码、文档或建议！

完整的开发环境、验证命令、分支与提交规范见 [docs/development.md](docs/development.md)，架构与模块边界见 [docs/architecture.md](docs/architecture.md)，活跃问题与建议批次见 [docs/iteration-plan.md](docs/iteration-plan.md)。本文仅列出入门步骤。

## 如何贡献

1. **Fork 本仓库**
2. 从 `master` 拉出分支（建议 `feature/<描述>`、`fix/<描述>`、`docs/<描述>`）
3. 提交更改并按规范写 commit（推荐 Conventional Commits，例如 `fix(server): 修复...`）
4. 推送分支并在 GitHub 上创建 Pull Request

## 提交前自检

- Rust 格式化、静态检查与测试（容器环境见 `docs/development.md`）：
  ```bash
  cargo fmt --all -- --check
  SQLX_OFFLINE=true cargo clippy --locked --workspace --all-targets \
    --no-default-features --features postgres,session-redis,cache-redis -- -D warnings
  SQLX_OFFLINE=true cargo test --locked --workspace \
    --no-default-features --features postgres,session-redis,cache-redis
  ```
  修改管理服务/MySQL 侧时同时跑对应 feature 的 check/clippy；修改日志/诊断时跑 `cargo test -p uchat_logging`。
- Flutter 改动：
  ```bash
  cd flutter/uchat_app
  flutter pub get --enforce-lockfile && flutter analyze && flutter test
  ```
- 工程基线：`crate/uchat_logging` 为前后端共享日志 crate，`bin/server` 提供 `uchat_server` 库目标 + 薄 `main.rs`，`flutter/uchat_app/rust` 属于根 workspace（单 `Cargo.lock`）。不要新增未初始化日志的 `env_logger` 或手改 FRB 生成文件。

## 规范摘要

- 不提交真实密钥、密码、连接串、session/token；`config.toml`、`.env` 不应进入版本库。
- 一个 commit 只做一类事；生成文件（`flutter_rust_bridge` 生成代码）不要手改，修改 `rust/src/api.rs` 后重新生成并一起提交。
- 修改协议/模型/数据库/安全默认值时，同步更新 `docs/architecture.md`、必要 ADR、`docs/iteration-plan.md` 与 `CHANGELOG.md`。
- 用户要求先审阅文档/方案时，保持相关文档改动未提交，待确认后再提交。

## Issue 反馈

- Bug 报告、功能建议请在 [Issue](https://github.com/DingWH03/uchat/issues) 区提交
- 报告 Bug 时请附上复现步骤、期望行为、实际行为及相关日志（脱敏后）
- 安全问题请优先通过私下渠道联系维护者，不要在公开 Issue 中粘贴真实凭据或可利用细节

## Pull Request 说明

- 请描述改动目的、方案、验证命令与结果、是否涉及数据库迁移/协议变化
- 关联相关 Issue（如适用）
- 保证 PR 不引入未使用依赖、真实凭据或无关更改

## 联系方式

如有疑问或合作意向，可通过 Issues 或邮件联系维护者。

感谢你的贡献！
