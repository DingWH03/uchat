# Uchat 当前改进方向

> 状态基线：v1.0.2 功能与发布流水线已落地。本文记录后续建议按优先级推进的方向；已完成能力见 [architecture.md](architecture.md)、[iteration-plan.md](iteration-plan.md) 与 [CHANGELOG](../CHANGELOG.md)。

## 1. 服务端

| 优先级 | 方向 | 现状/问题 | 目标 |
|--------|------|-----------|------|
| P1 | 单二进制双数据库发布 | 当前发布包仅含 PostgreSQL feature；PostgreSQL/MySQL 枚举的 `sqlx::Type` 映射不能在同一二进制内同时启用 | 抽象枚举解码/编码，去掉双 feature 冲突，使一个发布二进制同时支持 PostgreSQL/MySQL，并补齐双库 CI 集成 |
| P1 | 可观测性 | 已有异步轮转日志/健康检查，缺少指标与追踪 | 增加 Prometheus 指标（请求、WS 连接、Redis/DB 延迟、推送队列积压）、可选 OpenTelemetry/日志采集；请求 ID 贯穿日志与响应头 |
| P1 | 推送队列可靠性 | `push_outbox` worker 为单实例轮询，多实例可能重复投递 | 为 PostgreSQL/MySQL 增加领取任务锁（`FOR UPDATE SKIP LOCKED` / 乐观锁）、投递幂等键、失败分类与死信/告警 |
| P2 | 数据库治理 | 迁移、初始化脚本、备份说明已具备，缺少自动备份/恢复演练 | 增加 `docs/backup-restore.md` 与 `deploy/backup.sh`（pg_dump/MySQL dump + 本地存储归档/保留策略），CI 定期做迁移升级回归 |
| P2 | 安全与限流 | 已有 bcrypt、Redis 登录限速、Cookie 安全项 | 增加按接口/用户维度的限流、登录失败审计查询、可选 TOTP/2FA、管理员操作二次确认 |
| P2 | API 演进 | OpenAPI 已生成并有 CI diff | 增加 API 版本策略/废弃策略、错误码枚举与请求校验统一层；媒体上传增加分片/断点续传与配额 |

## 2. 客户端与 Flutter

| 优先级 | 方向 | 现状/问题 | 目标 |
|--------|------|-----------|------|
| P1 | iOS 发布 | iOS 目录存在，但未纳入 1.0.2 发布矩阵 | 补齐 Podfile/签名/APNs/JPush 配置，在 macOS CI 构建 IPA/TestFlight，真机验证推送与后台恢复 |
| P1 | Android 真机与厂商通道 | JPush 注册/登录生命周期和 mock 网关已验证；真实华为/小米/OPPO/vivo/荣耀通道未真机验证 | 配置极光控制台与厂商密钥，按厂商要求补齐可选通道依赖/签名，真机验证离线到达、点击跳转与权限流程 |
| P1 | 桌面发布体验 | Linux AppImage/deb/tarball、Windows portable/installer 已接入流水线 | Windows Authenticode 签名、Linux 多发行版 AppImage 冒烟测试、桌面自动更新/版本检查与崩溃恢复 |
| P2 | 客户端安全与存储 | AES-256-GCM 会话文件、SQLite 迁移/媒体 outbox、日志脱敏已落地 | 设备密钥可选系统 keyring/安全硬件存储、本地数据库加密评估、缓存容量策略与清理入口、敏感日志最小化 |
| P2 | 交互与可访问性 | 登录/聊天/编辑撤回/文件选择/诊断日志/基础 i18n 已具备 | 键盘导航、屏幕阅读器语义、消息搜索、草稿持久化、会话未读分页优化、通知点击深链路由 |
| P2 | 前端可观测性 | `LogService` 转发到共享 Rust 日志并可查看尾部 | Crash 上报（可脱敏）、启动性能 profiling、网络请求慢日志与用户可选诊断包导出 |

## 3. 工程、测试与发布

| 优先级 | 方向 | 目标 |
|--------|------|------|
| P1 | 发布签名与供应链 | GPG 签名 `SHA256SUMS`（`GPG_PRIVATE_KEY`/`GPG_PASSPHRASE`，公钥随资产发布）与 Android release keystore secrets 已配置；待 Windows Authenticode 签名、密钥轮换说明与 `cargo-deny`/`cargo-audit` CI |
| P1 | 跨平台 CI 冒烟 | Linux AppImage/deb 启动冒烟（xvfb）、Windows 安装/卸载检查、Android APK 安装/启动与签名校验；发布前运行 `live_e2e` 双库集成任务 |
| P2 | 测试体系 | 增加服务端 handler/DB trait fake 测试、WS handler 级测试、客户端重连/离线队列模拟服务测试；Flutter 增加设置/通讯录/群管理/推送生命周期 widget 测试 |
| P2 | 文档与模板 | 持续维护 `docs/deployment.md`、`docs/release-process.md`、`docs/improvement-directions.md` 与 ADR；发布说明自动从 CHANGELOG 生成并检查断链 |
| P2 | 工具链 | 保持最新 stable 工具链；定期验证 FRB codegen、cargokit、依赖升级与 lockfile 一致性（dependabot + `--locked`） |

## 4. 建议推进顺序

1. 先完成发布签名（GPG + Windows/Android 正式签名）和跨平台 CI 冒烟，保证每次发布可复现、可验证。
2. 服务端补齐可观测性与推送 worker 多实例安全，再做双数据库单二进制发布。
3. 客户端依次完成 iOS 发布链路、安卓厂商通道真机验证、桌面自动更新与安全存储增强。
4. 持续补测试与文档，把本轮已验证的手工检查逐步迁入 CI。
