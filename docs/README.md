# Uchat 工程文档索引

本目录是 Uchat 的工程文档入口。文档随代码同步维护；涉及协议、架构边界、安全默认值或用户可见行为的改动，应在同一轮迭代中更新对应文档，而不是事后补记。

> 当前文档基于第一轮整体检视整理并提交（代码基线 `7181e41`，文档整理提交 `aefdbc9`）；阶段 1 P0 的实现进度与验收状态以 [iteration-plan.md](iteration-plan.md) 为准。

## 推荐阅读路径

| 目标 | 先读 |
|------|------|
| 了解项目当前结构、数据流与已知风险 | [architecture.md](architecture.md) |
| 参与开发、配置环境、运行检查与提交 | [development.md](development.md) |
| 查看活跃问题、优先级与建议执行顺序 | [iteration-plan.md](iteration-plan.md) |
| 查看产品功能候选与后续路线 | [feature-roadmap.md](feature-roadmap.md) |
| 理解关键设计决策 | [adr/README.md](adr/README.md) |
| 部署服务端或安装客户端（快速版） | [deployment.md](deployment.md) |
| 生产部署 Wiki（Docker/1Panel/证书/备份/排障） | [wiki/deployment.md](wiki/deployment.md) |
| 普通用户使用手册 Wiki | [wiki/user-guide.md](wiki/user-guide.md) |
| 版本管理与旧 Release 清理策略 | [wiki/versioning.md](wiki/versioning.md) |
| Wiki 文档首页 | [wiki/README.md](wiki/README.md) |
| 维护者发布版本/打包 | [release-process.md](release-process.md) |
| 了解后续前后端/工程改进方向 | [improvement-directions.md](improvement-directions.md) |
| 查看下一轮 A（性能）+ B（功能）迭代计划 | [next-iteration-plan.md](next-iteration-plan.md) |
| 查看 v1.0.3 发布硬化与媒体/运维迭代计划 | [v1.0.3-plan.md](v1.0.3-plan.md) |
| 查看 v1.0.4 消息互动与群/多端增强计划 | [v1.0.4-plan.md](v1.0.4-plan.md) |
| 查看 v1.1.0 客户端交互重构设计 | [client-ux-redesign.md](client-ux-redesign.md) |
| 查看 v1.0.5 搜索归档、通知深化与安全基线计划 | [v1.0.5-plan.md](v1.0.5-plan.md) |
| 运维监控、推送死信与升级说明 | [operations.md](operations.md) |
| 备份与恢复手册 | [backup-restore.md](backup-restore.md) |
| 发布前真机 / 打包冒烟清单 | [real-device-checklist.md](real-device-checklist.md) |
| 查看或生成 REST API 文档 | [api/openapi.md](api/openapi.md) / [api/openapi.json](api/openapi.json) |
| 查看项目概览与快速开始 | [../README.md](../README.md) |
| 查看版本变更记录 | [../CHANGELOG.md](../CHANGELOG.md) |

## 文档清单

- [architecture.md](architecture.md)：总体分层、Rust 服务端/客户端核心/共享模型/Flutter 边界、HTTP 与 WebSocket 数据流、本地 SQLite 缓存、当前实现约束与已知差距。
- [development.md](development.md)：环境与 Docker 工具链、配置与初始化、构建/测试/代码生成命令、Commit 规范与质量门禁。
- [deployment.md](deployment.md)：服务端 deb/curl 脚本/tarball/Docker 快速部署、systemd、反向代理、客户端安装与 MySQL 构建说明。
- [wiki/README.md](wiki/README.md)：Wiki 文档首页与阅读路径。
- [wiki/deployment.md](wiki/deployment.md)：极详细生产部署手册（复用已有 PostgreSQL/Redis/RustFS、Docker Compose、GHCR 镜像、OpenResty + 1Panel 证书、HTTPS/WSS、验收、备份恢复、升级、监控、安全与排障）。
- [wiki/user-guide.md](wiki/user-guide.md)：面向最终用户与群管理员的完整用户手册。
- [wiki/versioning.md](wiki/versioning.md)：统一发布版本 + 协议/DB/最低客户端四维版本策略、426 强制升级与旧 Release 清理流程。
- [release-process.md](release-process.md)：版本/tag、Release 工作流、secrets、产物校验与发布步骤。
- [improvement-directions.md](improvement-directions.md)：v1.0.2 之后服务端、客户端与工程发布的优先级改进方向。
- [next-iteration-plan.md](next-iteration-plan.md)：已完成的下一次性能优化与功能扩展迭代记录（PostgreSQL-only 数据库策略）。
- [operations.md](operations.md)：Prometheus/Grafana、告警规则、推送死信、媒体清理与升级兼容说明。
- [backup-restore.md](backup-restore.md)：PostgreSQL + 本地存储备份/恢复脚本与演练手册。
- [real-device-checklist.md](real-device-checklist.md)：Android/Linux/Windows 打包与真机、JPush 真机验证清单。
- [v1.0.3-plan.md](v1.0.3-plan.md)：v1.0.3 发布硬化、媒体体验包与运维可靠性迭代记录。
- [v1.0.4-plan.md](v1.0.4-plan.md)：v1.0.4 消息互动包、群/多端增强与媒体预签名直传迭代记录。
- [v1.0.5-plan.md](v1.0.5-plan.md)：v1.0.5 全局搜索/归档、群与通知深化、桌面发布签名与 E2EE 设计基线记录。
- [iteration-plan.md](iteration-plan.md)：活跃问题唯一登记入口，包含优先级/状态/编号规则、问题总表、建议执行批次与验收标准。
- [feature-roadmap.md](feature-roadmap.md)：新功能候选池与产品路线想法，不混入活跃缺陷表。
- [adr/README.md](adr/README.md)：架构决策记录索引、模板与状态约定。
- [api/openapi.md](api/openapi.md)：由 `docs/api/openapi.json` 生成的 REST API 文档（生成物；接口变更后需同步）。
- [../admin/README.md](../admin/README.md)：独立 Web 管理面板模块（`/admin/`）的访问方式、功能与安全说明。
- [../CONTRIBUTING.md](../CONTRIBUTING.md)：贡献流程入口，详细规范引用本目录文档。

## 文档维护规则

1. **行为与文档同步**：功能、协议、默认值、配置文件或用户交互发生变化时，更新相关文档；用户可见变更同步 `CHANGELOG.md`。
2. **架构决策进入 ADR**：涉及跨模块边界、协议格式、存储结构、安全默认值、并发/性能策略等难以回退的决策，新增 `docs/adr/NNNN-*.md` 并更新索引。
3. **架构与计划分离**：`architecture.md` 描述当前实现与约束；`iteration-plan.md` 只登记活跃问题与待拍板方案；`feature-roadmap.md` 只放产品候选。
4. **用户拍板前不代改**：用户要求先检视/先看方案时，只做只读分析；用户要求先审阅文档时，文档改动保持未提交，待确认后再提交。
5. **图表使用 Mermaid**：流程图、时序图、状态图尽量使用 GitHub/GitLab 可直接渲染的 `mermaid` 代码块。
6. **不写死个人路径与真实凭据**：文档中的路径使用仓库相对路径；配置示例使用占位值，不出现真实数据库/Redis/MinIO 密码或 token。
7. **中文为主，标识符保持原文**：说明使用中文，crate、API、命令、文件名保持代码原样。
8. **验证证据优先**：不能验证的平台、环境或外部依赖（数据库、Redis、MinIO、移动设备等）必须如实标注，不把未验证行为写成已完成。
9. **问题编号不复用**：新增问题使用 `ISSUE-NNN`，历史编号保持不变；验收通过后归档到历史/变更记录。
