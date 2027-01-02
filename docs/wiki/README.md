# Uchat Wiki 文档入口

本 Wiki 面向部署运维人员与普通用户，提供比工程文档更完整的操作步骤、配置说明、验证方法与排障手册。所有示例中的域名、密码、IP、容器名均为占位符，请替换为你的实际环境值；真实凭据不要提交到仓库或写入公开文档。

## 页面索引

| 文档 | 适用对象 | 内容 |
|------|----------|------|
| [deployment.md](deployment.md) | 部署 / 运维 / 值班人员 | 从零到上线的完整部署手册：架构、依赖、数据库、Redis、RustFS/S3、Docker Compose、OpenResty、1Panel 证书、HTTPS/WSS、客户端安装、备份恢复、升级、监控、安全与排障 |
| [versioning.md](versioning.md) | 发布 / 开发 / 运维 | 版本管理策略：统一发布版本、协议 vN、数据库 Schema、最低客户端版本、426 强制升级、旧 Release 清理流程 |
| [user-guide.md](user-guide.md) | 普通用户 / 管理员 | 客户端安装、登录注册、私聊/群聊、消息转发/回应/收藏/置顶/搜索、群管理、设备管理、通知设置、常见问题 |
| [../deployment.md](../deployment.md) | 快速查阅 | 原有部署快速手册（保留 deb/curl/systemd 方式） |
| [../operations.md](../operations.md) | 运维 | 监控指标、告警、推送死信、媒体清理、协议兼容 |
| [../backup-restore.md](../backup-restore.md) | 运维 | 备份脚本与恢复演练 |
| [../real-device-checklist.md](../real-device-checklist.md) | 测试 / 发布 | 真机与跨平台验收清单 |
| [../client-ux-redesign.md](../client-ux-redesign.md) | 客户端开发 / 产品 | v1.1.0 客户端交互重构调研、信息架构与页面清单 |

## 推荐阅读顺序

1. 先读架构图和端口规划： [deployment.md §1](deployment.md#1-架构与端口规划)
2. 按“部署前检查 → 准备依赖 → 配置服务 → 启动验证”执行：[deployment.md §2](deployment.md#2-部署前检查清单) 到 [§7](deployment.md#7-启动与验收)
3. 配置反向代理和 HTTPS：[deployment.md §6](deployment.md#6-反向代理https-与证书)
4. 配置备份和监控：[deployment.md §9](deployment.md#9-备份恢复与升级)
5. 了解版本兼容与旧版本清理：[versioning.md](versioning.md)
6. 发给最终用户：[user-guide.md](user-guide.md)

## 约定

- 命令中以 `sudo` 开头的需要 root 权限；Docker 命令根据主机权限决定是否加 `sudo`。
- 所有配置修改后都用 `nginx -t` / `docker compose config` / `systemctl reload` 或容器 reload 做语法检查，再重载。
- 发布前必须完成文档中的“验收清单”，不能只验证 `/healthz`。
