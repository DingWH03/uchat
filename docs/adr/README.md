# 架构决策记录（ADR）

本目录记录 Uchat 中影响长期演进的架构与协议决策。每条 ADR 说明背景、决策、后果与备选方案，作为实现、评审与回滚的基线。

## 索引

| 编号 | 标题 | 状态 | 关键主题 |
|------|------|------|----------|
| [0001](0001-rust-core-flutter-ui.md) | Rust 共享模型/客户端核心与 Flutter UI 边界 | Accepted | monorepo、FRB、Rust 业务状态、SQLite 本地缓存 |
| [0002](0002-websocket-protocol.md) | 统一 WebSocket 协议并引入版本/大小约束 | Accepted | 统一二进制帧 FrameCodec、协议版本、帧上限 |
| [0003](0003-admin-panel-service.md) | 独立 Rust 管理面板服务与内部管理 API 监听 | Accepted | uchat-admin、内部管理端口、同源代理、CSRF/安全头 |
| [0004](0004-shared-logging-and-workspace.md) | 统一 Workspace、共享日志与前后端诊断 | Accepted | uchat_logging、异步轮转日志、诊断脱敏、单 workspace |
| [0005](0005-release-packaging.md) | 客户端与服务端发布产物形态 | Accepted | AppImage/deb/tarball、Windows portable/installer、Android APK、systemd/curl 服务端部署 |
| [0006](0006-e2ee-threat-model.md) | 端到端加密威胁模型、密钥管理与设备迁移 | Proposed | X3DH/Double Ratchet、Sender Keys、设备迁移/吊销、服务端功能降级 |
| [0007](0007-desktop-signing-and-updates.md) | Windows 代码签名与桌面端更新校验 | Accepted | Authenticode 可选签名、SHA256SUMS/GPG、手动更新提示 |

## 状态约定

- `Proposed`：已提出，等待维护者拍板或实现。
- `Accepted`：已作为当前实现基线；后续变更需新增 ADR 或在原 ADR 标记被取代。
- `Superseded by NNNN`：被后续 ADR 取代，保留历史原因。
- `Deprecated`：不再采用，但代码中可能仍有过渡实现。

## 新增 ADR 流程

1. 复制 [template.md](template.md) 为 `NNNN-<short-kebab-title>.md`，编号递增。
2. 填写背景、决策、后果、备选方案与验证方式；未拍板时状态写 `Proposed`。
3. 更新本索引；实现落地且确认后改为 `Accepted`。
4. 若取代旧决策，更新旧 ADR 状态并互相链接。
5. ADR 属于文档变更；用户要求先审阅时保持未提交。

## 相关文档

- 架构现状：[../architecture.md](../architecture.md)
- 开发与协作规范：[../development.md](../development.md)
- 活跃问题与计划：[../iteration-plan.md](../iteration-plan.md)
- 文档索引：[../README.md](../README.md)
