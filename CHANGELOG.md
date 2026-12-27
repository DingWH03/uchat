# Changelog

All notable changes to this project will be documented in this file.

格式说明：

- Added：新功能
- Changed：变更/优化
- Fixed：修复
- Removed：删除/废弃
- Deprecated：标记为废弃

## [Unreleased]

### Added

- 服务端消息增量接口（after）支持 `limit` 参数（默认 500），登录成功下发 `HttpOnly; SameSite=Lax` 的 `session_id` Cookie。
- 客户端新增 SQLite 本地缓存、增量同步、事件广播、Cookie Jar 会话保持。
- Flutter 端新增 Riverpod 状态管理、主框架/会话/通讯录/我的页面、服务器地址设置与聊天消息组件。

### Changed

- Flutter 登录页与聊天页重构，业务访问改为 repository/provider 结构；新增生成绑定。

### 已知问题

- 客户端 WebSocket 使用二进制帧，服务端仍以 JSON 文本收发，协议尚未对齐（`ISSUE-001`），实时消息链路暂不可用；详情与修复计划见 `docs/iteration-plan.md`。

## [1.0.0] - 2025-07-06

### Added

- 发布第一个正式版本
- 支持 RESTful API 和 WebSocket 长通信连接支持
- 使用 Redis, Mysql 和 Minio。
