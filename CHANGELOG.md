# Changelog

All notable changes to this project will be documented in this file.

格式说明：

- Added：新功能
- Changed：变更/优化
- Fixed：修复
- Removed：删除/废弃
- Deprecated：标记为废弃

## [Unreleased]

_暂无未发布变更。_

## [1.1.0] - 2027-01-03

### Client UX Redesign
- **会话页重构**：移除右上角 4 个同级图标，改为顶部搜索条 + 右上角单个 `+` 聚合菜单（发起群聊/添加好友/加入群聊）；收藏夹移至“我的”，会话同步由下拉刷新与事件驱动。
- **通讯录重构**：顶部快捷区提供“新的朋友”（待处理角标）、“添加好友”、“我的群聊”、“加入群聊”；好友列表支持搜索与首字符分组，点击好友进入独立资料页。
- **新增独立页面**：`FriendRequestsScreen`（待处理/我发出的/历史记录筛选）、`AddFriendScreen`（我的 ID、查找预览、关系状态与申请）、`GroupsScreen`、`AddGroupScreen`（群预览与申请）、`CreateGroupScreen`、`FriendProfileScreen`、`GroupInfoScreen`、`GroupMembersScreen`、`GroupFilesScreen`、`GroupJoinRequestsScreen`、`PinnedMessagesScreen`、`ProfileEditScreen`、`AccountSecurityScreen`、`ChangePasswordScreen`、`DevicesScreen`、`NotificationSettingsScreen`、`DiagnosticsScreen`、`AboutScreen`。
- **聊天页调整**：标题区域可点击进入好友/群资料；右上角仅保留搜索与“更多”菜单（导出消息/消息免打扰/聊天信息）；群公告、置顶消息与群管理集中管理，置顶消息改为独立页面。
- **统一搜索页**：搜索框 + 全部/联系人/群聊/消息记录筛选；服务端全局搜索失败时回退本地消息搜索；数字查询提供按用户 ID 加好友、按群号加群入口。
- **我的页重构**：个人资料卡片进入资料编辑；账号与安全、通知设置、收藏夹、服务器与语言、诊断日志、关于与退出登录分组展示，复杂设置不再使用 Dialog。
- 保留 Flutter Material 3 原生样式；新增中英文文案与页面导航/好友申请/加好友/加群/搜索/聊天更多菜单 widget 测试。

### Server / Data
- **好友申请历史**：PostgreSQL 迁移 v13 新增 `friend_request_history`；同意/拒绝申请时保留历史记录（状态、申请时间、处理时间）。
- **好友申请概览**：新增 `GET /friend/requests/overview` 返回待处理收到、待处理发出与历史记录；原 `/friend/requests` 接口保持兼容；客户端 Rust 核心与 FRB 桥接复用原函数并提供旧服务端回退。
- **好友申请刷新事件**：发送、自动同意、同意、拒绝好友申请时向相关用户广播联系人刷新事件。
- **群资料预览**：`/group/info` 允许非群成员查看群名称、群号与成员人数（隐藏公告与禁言策略）；`GroupDetailedInfo` 新增 `member_count`（向后兼容默认值）。
- 协议版本保持 v5；数据库 schema 升至 v13；最低客户端版本保持 1.0.5；OpenAPI 文档与设计说明 `docs/client-ux-redesign.md` 同步更新。

### Tests / Docs
- Rust workspace 检查/测试/clippy、MySQL feature 检查、OpenAPI diff、Flutter analyze/test（20 项）通过；升级演练覆盖 v1~v13 与 `friend_request_history` 表。

## [1.0.5] - 2026-12-31

### Search & Archive (Priority A)
- **全局服务端搜索**：新增 `GET /message/search/global`，覆盖当前用户可见私聊与所在群聊，支持时间/ID/会话类型 keyset 分页，参数化 ILIKE 转义。
- **搜索索引**：PostgreSQL 迁移 v10 启用 `pg_trgm` 并为私聊/群消息正文建立 GIN 三元组索引。
- **消息导出**：新增 `GET /message/export` 导出会话历史；Flutter 聊天页新增导出对话框并支持复制；Flutter 首页新增全局搜索页面。
- **消息归档**：迁移 v10 新增 `messages_archive`/`ugroup_messages_archive`；新增 `[archive].retention_days` 配置与后台每日归档任务（分批迁移并清理关联互动数据），新增 `uchat_archived_messages_total` 指标。

### Group & Notification Depth (Priority C)
- **群文件删除**：新增 `DELETE /group/files`（发送者本人或群主/管理员），撤回消息并从群文件列表隐藏；Flutter 群文件弹窗支持删除。
- **通知精细偏好**：迁移 v11 为通知设置增加私聊/群聊分类开关、静默时段起止分钟和用户时区偏移；推送入队前统一过滤全局关闭、免打扰、分类关闭、静默时段与按会话静音（@提及绕过会话静音）；Flutter 个人页可配置。
- **推送死信管理 API**：新增管理员接口 `GET /manager/push/dead-letters`、`POST /manager/push/dead-letters/retry`、`DELETE /manager/push/dead-letters`，支持查看、重新入队与删除死信。

### Desktop & Release (Priority B)
- **Windows 可选 Authenticode 签名**：发布流水线增加可选签名步骤（需配置 `WINDOWS_SIGN_PFX_BASE64`/`WINDOWS_SIGN_PFX_PASSWORD`），未配置时自动跳过并提示；新增 ADR-0007 记录签名与更新校验策略。

### Security (Priority D)
- **审计日志**：迁移 v12 新增 `audit_logs`；登录/注销/远程下线/群禁言/全员禁言/群文件删除等敏感操作写入审计记录；新增管理员查询接口 `GET /manager/audit-logs`。
- **E2EE 设计基线**：新增 ADR-0006 明确端到端加密威胁模型、X3DH/Double Ratchet 与群 Sender Keys 密钥体系、设备迁移/吊销、服务端搜索/推送/转发的降级策略与分阶段落地计划（当前仅设计，未实现加密协议）。

### Versioning / Release
- 引入统一发布版本 + 协议版本 + 数据库 Schema + 最低客户端版本四维版本管理：新增公开 `GET /meta/version`，`/healthz` 暴露兼容性元数据；所有客户端 HTTP/WS 请求携带 `X-Uchat-Client-Version` 与 `X-Uchat-Protocol-Version`，缺失/协议不匹配/低于 `min_client_version` 返回 HTTP/WS 426 并附升级地址；客户端启动预检并展示不兼容升级提示。
- 新增 `tools/version_info.py`、`tools/prune_releases.py` 与 `docs/wiki/versioning.md`；发布工作流自动追加兼容矩阵；旧 GitHub Release 仅保留最新稳定版（保留 git tag）。
- 修复 Linux 桌面客户端因错误路径触发 Rust backtrace 与 Flutter libunwind 符号冲突导致的启动闪退（Linux 入口禁用 GUI 进程 Rust backtrace 捕获）。
- 改进客户端服务器地址处理：支持省略协议自动补全并校验 URL；优化网络错误/AnyhowException 提示，避免 Android 注册仅显示模糊的 anyhow exception；补充 Android/Linux 注册登录冒烟验证。
- 修复 Android release 构建在 Rust 1.101 + Cargokit 下因 `linker_messages` 警告被 `CARGO_BUILD_WARNINGS=deny` 拒绝的问题（客户端/Flutter bridge crate 允许该 lint 警告）。
- 修复 Android 端 HTTPS/WSS 无法连接：客户端 TLS 改为内置 Mozilla `webpki-roots` + 系统证书 + 私有 CA（`UCHAT_CA_CERT_FILE`/`UCHAT_CA_CERT_DIR`/`SSL_CERT_FILE`/`SSL_CERT_DIR` 及应用数据目录 `ca_cert.pem`、`ca_cert/`；Android 额外读取系统 CA 目录），解决 `rustls-native-certs` 在 Android 根证书为空的问题。
- 对齐 rsterm 完善 Android 工程：`allowBackup=false`/`fullBackupContent=false`、`networkSecurityConfig` 允许局域网明文 HTTP 与系统/用户 CA、ProGuard/R8 规则、release 缺少签名凭据时 fail-closed；新增前台服务/唤醒锁/Lifecycle 后台保活（`UchatBackgroundService` + MethodChannel）。

### Tests / Docs
- `tools/upgrade_drill.sh` 升级到 PostgreSQL v1~v12 并校验归档/审计/搜索扩展与偏好字段；本地 Docker live E2E 覆盖全局搜索、导出、群文件删除、通知精细偏好等；OpenAPI、架构/运维/发布/真机检查与演进计划文档同步更新。

## [1.0.4] - 2026-12-31

### Message Interactions
- **消息转发**：新增 `POST /message/forward`，支持一次多选多条消息转发到多个好友/群会话（服务端校验源消息访问权限、目标会话成员与群禁言状态，保持消息类型并广播 WS 事件）；Flutter 聊天页支持长按多选、选择好友/群目标转发。
- **表情回应**：迁移 v9 新增 `message_reactions` 表；新增 `POST/GET /message/reaction`、`GET /message/reactions`；协议升级 **v5** 新增 `MessageReactionsUpdated` 帧实时广播；Flutter 气泡展示回应聚合与数量、点击切换，长按选择常用表情；客户端 SQLite schema 升至 v5 持久化回应并在 WS 事件中实时更新。
- **消息收藏/置顶**：新增 `message_favorites` 与 `pinned_messages` 表及 `/message/favorite(s)`、`/message/pin(s)` 接口；Flutter 收藏夹页面支持查看/取消收藏/跳转会话，聊天页显示置顶消息栏与置顶弹窗。
- **会话内服务端搜索**：新增 `GET /message/search`（群成员校验、关键词转义、时间倒序 keyset 分页）；Flutter 聊天页新增服务端搜索页面，可查看完整匹配消息。

### Group & Multi-device Controls
- **群禁言/全员禁言**：迁移 v9 为 `group_members` 增加 `muted_until`、`ugroups` 增加 `mute_all`；新增 `/group/mute/member`、`/group/mute/all`，群主/管理员可设置成员禁言时长或全员禁言，普通成员被禁言/全员禁言时发送与转发消息被拒绝（管理员/群主豁免）；Flutter 群管理支持开关与成员禁言操作。
- **群文件**：新增 `GET /group/files` 聚合群内非文本消息并按时间倒序分页；Flutter 群管理可查看群文件列表。
- **设备与会话管理**：登录捕获 User-Agent 设备信息；新增 `GET /auth/sessions` 与 `POST /auth/sessions/revoke`（仅返回会话指纹标识，当前设备不可远程下线）；Flutter 个人页新增设备管理，可查看设备/IP/登录时间并下线其他设备。
- **通知偏好/免打扰/会话静音**：迁移 v9 新增 `user_notification_settings` 与 `conversation_mutes`；新增 `/user/notification-settings` 与 `/message/mute` 接口；推送入队前按全局关闭、免打扰和会话静音过滤（@提及可绕过会话静音），新增 `uchat_push_suppressed_total` 指标；Flutter 个人页可设置推送开关/免打扰，聊天页可设置会话免打扰时长或永久静音。
- **媒体预签名直传**：新增 `POST /message/media/ticket` 与 `/message/media/commit`，MinIO/S3 返回预签名 PUT URL 与必需请求头，客户端流式直传并带进度/取消，提交时异步生成缩略图；本地存储返回 `direct=false` 自动回退 multipart 上传；live E2E 覆盖直传提交路径。

### Docs / Compatibility
- 协议版本升至 v5（旧版帧返回 426 升级提示）；PostgreSQL 迁移升至 v9；OpenAPI 与架构/发布/升级演练文档同步更新；本地 Docker 全链路 live E2E 3 项与 Flutter analyze/test 通过。

## [1.0.3] - 2026-12-31

### Performance / Observability (2026-12-31)
- 新增 Prometheus 指标模块（`bin/server/src/metrics.rs`），内部管理监听提供 `GET /metrics`：HTTP 请求计数/延迟直方图、WS 连接与帧、消息发送/错误、广播耗时与收件人数、推送入队/成功/失败/积压、媒体上传；`x-request-id` 支持上游透传并保留在响应头/请求上下文。
- WebSocket 热路径优化：握手后连接上下文携带已认证 `user_id`，发送/编辑/撤回/输入状态改用 `*_as` 方法，不再逐条查询 Redis session；连接每 30s 定时复验会话。
- 广播优化：`SenderStore` 维护本地 `user_id -> session` 索引，Redis SessionManager 发送不再逐用户执行 `SMEMBERS`；`EventBus` 本地批量投递且跨实例只发布一次 Pub/Sub。
- 媒体上传上限 25 MiB，multipart 分块读取并在超限时提前拒绝；`ObjectStorage::upload` 改用 `bytes::Bytes`，S3 上传避免额外 `Vec` 复制。
- PostgreSQL 迁移 v7：新增消息变更/会话组合索引、`push_outbox` 租约字段（`locked_by`/`locked_until`）与 `FOR UPDATE SKIP LOCKED` 原子领取，worker 带租约（过期自动回收）并上报队列积压指标。
- 架构拆分：`api/request/message` 拆分为 `send/edit/read/media/changes`；PostgreSQL 消息存储拆分为 `history/idempotency/read/changes`；保持现有 REST/WS 行为兼容。
- 新增 `tools/loadtest/` k6 HTTP/WS 压测脚本与基线说明；数据库策略调整为仅维护 PostgreSQL（MySQL 代码/迁移冻结兼容）。

### Features (2026-12-31)
- 协议升级 v4：新增引用回复与群聊 @提及字段，服务端校验回复目标属于同一会话、提及仅保留当前群成员（去重并限制上限）；`SessionMessage`、PostgreSQL、REST 同步、客户端 SQLite（schema v4）与 Flutter 全链路支持。
- Flutter 聊天页：长按任意消息回复、引用摘要展示、`@用户名` 自动识别提及并高亮/前台提示；推送对提及用户标题加 `[有人@你]` 前缀。
- 群加入审批：`POST /group/join` 改为提交申请，新增 `GET /group/join/requests` 与 `POST /group/join/review`（群主/管理员审批，入群后失效成员缓存）；Flutter 群管理支持审批。
- 群公告：`GroupDetailedInfo.announcement` 与 `PATCH /group/announcement`（群主/管理员），聊天页顶部展示、群管理可编辑。
- 本地消息搜索：SQLite 关键字/会话过滤/keyset 分页搜索（转义 LIKE 通配符），新增 FRB `searchMessages` 与 Flutter 搜索页，可点击结果进入会话。
- 文档/OpenAPI：更新架构、开发、部署、迭代计划与 `docs/api/openapi.json`/`openapi.md`。

### Media Experience (2026-12-31)
- 图片缩略图：服务端使用 `image` crate 为 JPEG/PNG 生成最大 320px JPEG 缩略图；WebP/GIF/视频在安装 `ffmpeg` 时尽力截取首帧；缩略图约定路径 `uuid_thumb.jpg`，生成失败回退原图，不阻塞消息发送。
- Flutter 媒体消息加载缩略图（失败回退原图），视频消息展示首帧封面与播放标识；新增上传进度条（按字节进度事件更新）与取消上传按钮。
- 客户端 Rust 新增流式 multipart 上传（64 KiB 分块、`http-body-util` 流、严格进度回调与取消标记）；显式取消不上传/不落 outbox，网络失败自动回退本地 outbox 重试；FRB 新增 `sendMediaMessageWithProgress` / `cancelMediaUpload` 与 `media_upload_progress` 事件。
- 媒体上传前后端统一 25 MiB 限制；新增孤儿媒体清理任务（每 6 小时，仅清理超过 24 小时且未被消息/缩略图引用的 `media/` 对象），`ObjectStorage` 增加对象列举（本地递归/MinIO 分页），指标新增缩略图与清理计数。

### Operations / Release Hardening (2026-12-31)
- 旧协议兼容：服务端收到 v3 帧返回 `ServerMessage::Error { code: 426 }` 升级提示后关闭连接，并在 `docs/operations.md` 记录 v4 兼容策略。
- 推送死信：PostgreSQL 迁移 v8 新增 `push_dead_letters`，达到最大重试或负载无法解析的推送在事务内归档并移出 outbox；新增 `uchat_push_dead_letter_total` 指标与死信排查 SQL。
- 备份恢复：新增 `deploy/backup.sh`（PostgreSQL `pg_dump -Fc` + 本地存储归档 + SHA256 + 保留策略）与 `deploy/restore.sh`（`--yes` 保护、路径穿越检查、支持仅 DB/仅存储/新库恢复），新增 `docs/backup-restore.md`；本地 Docker 完成备份恢复演练。
- 可观测性运维：新增 `docs/operations.md`、`deploy/monitoring/`（Prometheus 配置/告警规则/Grafana 仪表盘/Compose），并将 `tools/upgrade_drill.sh` 加入仓库用于 v1.0.2→v1.0.3 升级演练。
- 升级与发布：版本号升级至 `1.0.3`；补充 v1.0.3 发布流程、旧客户端升级说明与真机/打包冒烟检查清单（`docs/real-device-checklist.md`）。


## [1.0.2] - 2026-12-30

### Release / Packaging (2026-12-30)
- 服务端发布：新增 `uchat-server_<version>_linux-x64.tar.gz`、`uchat-server_<version>-1_amd64.deb`、systemd 单元（`uchat-server.service`/`uchat-admin.service`）、`deploy/install-server.sh`（curl 一键安装、SHA256 校验、`--config/--enable/--uninstall/--purge`）与 [docs/deployment.md](docs/deployment.md) 部署手册；默认发布 PostgreSQL feature，支持通过 `UCHAT_SERVER_FEATURES` 构建 MySQL 版本。
- Linux 客户端发布：通过 cargokit 自动打包 Rust bridge 动态库，新增 portable tarball、AppImage 与 `.deb` 打包脚本（`packaging/linux/`）。
- Windows 客户端发布：新增 Flutter Windows runner 与 `packaging/windows/build-windows.ps1`，生成 portable zip、7-Zip SFX 单文件 portable exe 与 Inno Setup 安装版；内置 `third_party/7zip-sfx` 与 MSVC runtime 打包逻辑。
- Android 发布：新增 release keystore 环境变量签名配置、split-per-abi APK 收集与 `libuchat_app_native.so` 校验脚本；新增 FRB loader stem 修正与校验脚本 `tools/fix_frb_loader.py`。
- 新增 `.github/workflows/release.yml`（tag 触发、质量门禁、多平台构建、资产校验、SHA256SUMS、GPG 签名、draft GitHub Release）与 `docs/release-process.md`；CI 校验 `fix_frb_loader.py`。
- 客户端 `reqwest` 切换 rustls（移除 OpenSSL 跨平台构建依赖）；更新 Flutter `build.sh` 使用 cargokit。
- 新增 `docs/improvement-directions.md`，记录 v1.0.2 之后服务端/客户端/工程发布改进方向；GPG 发布签名与 Android release keystore secrets 已配置到仓库并归档至私有 keys 仓库。
### Engineering / Logging (2026-12-30)
- 新增共享 `crate/uchat_logging`：非阻塞有界队列 + 后台批量落盘、按大小轮转、文件数量/保留天数清理、控制台镜像、panic hook、`UCHAT_LOG_*`（`RUST_LOG` 级别回退）配置、常见凭据与私钥脱敏、有界日志尾读取；含 9 个单元测试。
- 服务端/管理服务接入：移除 `env_logger`；`uchat-server` 新增 `[log]` 配置与 `LoggingConfig`，`bin/server` 拆分为 `uchat_server` 库目标 + 薄 `main.rs`；`uchat-admin` 改为无 panic 配置解析与优雅关闭，退出时 flush/join 日志线程。
- Flutter 前端日志：Rust bridge 初始化 `<data_dir>/logs/uchat.log` 并新增 `log_message` / `diagnostics_log_path` / `diagnostics_log_tail` FRB 绑定；新增 Dart `LogService`、Flutter 异常转发与个人页“诊断日志”弹窗（显示路径与脱敏尾部）。
- Workspace 统一：`flutter/uchat_app/rust` 并入根 workspace，删除独立 `Cargo.lock`；`cargo fmt/clippy/check/test/doc` 与版本校验单点覆盖全部 Rust crate。
- 工程基线补齐：`clippy.toml`、`.editorconfig`、`.gitattributes`、`.cargo/audit.toml`、dependabot、Issue/PR 模板、`SECURITY.md`、`SUPPORT.md`；Dockerfile 适配统一 workspace 与 `/var/log/uchat`；CI 增加 `--locked`、`cargo doc -D warnings`、OpenAPI 文档 diff、Flutter `pub get --enforce-lockfile`。
- 验证：服务端 `[log]` 持久化与健康检查、管理服务优雅退出日志落盘、`cargo doc` / Flutter analyze/test（14 个测试）与 clippy 检查通过。
### China Push / JPush (2026-12-30)
- 中国环境推送方案：Android 不依赖 Google FCM，新增极光 JPush 作为统一推送提供方（单一 SDK 聚合华为/小米/OPPO/vivo/荣耀等厂商通道与 iOS APNs），保留原有 `webhook` 通用网关模式。
- 服务端 `[push].provider` 支持 `webhook` / `jpush`：JPush 模式实现 Basic 鉴权、`audience.registration_id`、Android/iOS 通知与业务 extras、`apns_production` 与 TTL；`PushTokenRequest` 增加 `provider`，迁移 v6（MySQL v7）为 `push_tokens` 增加 provider 列，worker 仅投递当前 provider 的 token；无设备 token 时直接清理队列项。
- 推送 token 注册接口默认使用当前服务端 provider（也支持客户端显式指定）；`ApiClient`/FRB 新增推送 token 注册/注销绑定。
- Flutter 集成 `jpush_flutter 3.6.4`：新增 `PushService`（登录/自动登录后注册 registration_id、重连刷新、退出登录先注销）、`pushServiceProvider`、Android JPush 仓库/占位符/通知权限与 iOS 后台推送模式；Linux 等非移动平台自动跳过。
- 验证：真实 PostgreSQL 18.7（从 v5 升级 v6）与 MySQL 8.4（全新 v1~v7）实库迁移、API、`live_e2e` 与 mock JPush 网关验证通过（Basic 头、registration_id 过滤、Android/iOS payload）；Flutter analyze 零 issue、12 个 widget/单元测试通过。
- 说明：真实华为/小米/OPPO/vivo/荣耀厂商通道与 APNs 仍需在极光控制台及厂商后台配置应用密钥后真机验证。
### Message reliability / Push / Toolchain (2026-12-27)
- 消息幂等：服务端发送接口按 `(sender_id, client_id)` 幂等去重（迁移 v4 `message_idempotency`），重复提交返回原消息 ID/timestamp 并补发 ACK，客户端离线文本/媒体发送接入 `client_id`。
- 编辑/撤回离线补偿：`messages`/`ugroup_messages` 增加 `updated_at`/`edited_at`/`recalled`，新增 `GET /message/changes` 增量接口；客户端 SQLite 保存变更游标，重连/同步时拉取并应用离线期间的编辑与撤回。
- 媒体离线队列：客户端 SQLite schema 升至 v3，`outbox` 增加 `message_type`/`file_name`/`payload`，断线媒体走 REST `/message/media` 补发并本地入库，文本仍走 WS 补发。
- 客户端会话安全：新增 `secure_store.rs`，会话 token 以 AES-256-GCM 加密文件保存（设备密钥权限 `0600`），旧 SQLite 明文 `sessions` 自动迁移并清理；`restore_session`/登录/退出全部接入。
- 登录限速跨实例：新增 `LoginRateLimitBackend`，启用 `session-redis` 时通过 Redis `login_fail:{ip}` 共享失败计数，否则退化为内存实现。
- 持久推送：迁移 v5 新增 `push_tokens`/`push_outbox` 与 `PushDB` 双后端；新增 `POST/DELETE /push/token`、`ApiClient` 推送 token 方法；离线消息先入队，后台 worker 注入设备 token、Bearer 鉴权投递、指数退避重试（最多 5 次）并清理成功条目。
- 在线判定修正：推送目标仅排除存在活跃 WebSocket 连接的用户（Redis `ws_online:{user_id}` 或内存 sender 表），避免仅持有登录会话的后台设备漏收推送。
- 数据层与脚本：迁移 v4/v5 与 MySQL v6（清理旧触发器，联系人/群组时间戳由 DB 实现单调推进）；MySQL 8.4 实库完成迁移 v1~v6、API 与 `live_e2e`；`tools/init_postgresql.py`/`tools/init_mysql.py` 改为读取并执行同一批迁移 SQL 与 `_uchat_migrations`。
- 工具链：`rust-toolchain.toml`、CI 与 Dockerfile 改为最新 stable；`flutter_rust_bridge` 升级 2.13.0 并用 2.13.0 codegen 重生成 Rust/Dart 绑定；CI 增加 bridge fmt/clippy 检查。
- Flutter：聊天媒体与头像选择改用 `file_selector` 原生文件选择器；新增关键路径 widget 测试（登录成功/失败、聊天发送与 typing、发送失败恢复输入、长按编辑/撤回、撤回/文件气泡）；修正聊天页 initState/dispose 中 Riverpod 状态修改与容器读取问题。
- 文档与 OpenAPI：重新生成 `docs/api/openapi.json`/`openapi.md`（含 `/push/token`）；同步 README、架构、开发规范、迭代计划与工具说明。

### Reliability / Tooling (2026-12-27)
- 消息可靠性：WebSocket 协议 v3 增加 ACK/Error/MessageUpdated/Typing 帧；客户端新增 SQLite outbox 离线发送队列、重连自动补发、ACK 清理与失败回滚/提示。
- 消息编辑/撤回：仅发送者本人可操作，服务端更新正文并广播给会话成员；Flutter 长按消息触发编辑/撤回并实时更新。
- 输入状态：WS 临时 Typing 帧与 Flutter 正在输入提示（2 秒节流、3 秒自动消失）。
- 推送通知：可选 `[push]` Webhook 配置，离线接收者异步 POST 推送（Bearer token/超时/失败日志不阻塞主链路）；Flutter 前台非当前会话新消息应用内提醒。
- 管理面板：`UCHAT_ADMIN_TRUSTED_PROXIES` 多级可信代理 CIDR 链解析（防伪造 XFF）；新增真实 Chrome CDP 浏览器 E2E 脚本并实测通过登录/概览/用户/私聊/群聊/退出完整流程。
- OpenAPI：新增接口补齐 `utoipa` 注解与 doc 注册，提供 `--print-openapi` 离线导出，重新生成 `docs/api/openapi.json` / `openapi.md`（59 个路径，版本 1.0.2）。
- Flutter 迁移到 `material_ui ^1.14.0`，移除废弃 `flutter/material.dart` 直接依赖；`flutter analyze` 零 issue。
- `cargo fmt --all` 完成；清理 dead code/unused 警告，`cargo clippy --workspace --all-targets ... -- -D warnings`（PostgreSQL 与 MySQL feature）通过；CI 硬门禁更新。

### Verification / Media (2026-12-27)
- 在真实 PostgreSQL 18.7、Redis 与 RustFS(S3) 环境完成迁移 v1~v3、`/readyz`、`live_e2e` 全链路验证（迁移、好友/群管理、媒体上传、已读游标、事件、keyset 同步）；RustFS 媒体对象公开读取返回正确 `image/png`。
- 媒体上传按魔数/扩展名返回精确 Content-Type（不再使用 `image/*` 等通配 MIME），确保浏览器/Flutter 图片渲染兼容。
- 针对真实远程基础设施延迟：联系人列表好友/群组查询并发化；Redis 在线状态批量查询改为 pipeline（分批 200 用户），状态查询限制最多 500 个用户。

### Events / Protocol / i18n (2026-12-27)
- 多会话登录/退出仅在首次上线与最后下线时广播在线事件；资料/头像更新会发出 UpdateProfile 事件并推进好友/群成员联系人时间戳，离线重连可同步新资料。
- 事件广播按类型收敛可见范围：登录/登出仅好友可见，资料更新覆盖好友与同群成员。
- 事件 ID 改为时间戳+节点+序列的 Snowflake 风格生成；帧协议版本升级为 v2 以明确拒绝旧布局事件帧。
- 登录/重连同步通过好友在线状态快照补发错过的在线状态变化；群改名向群成员广播 UpdateProfile 事件。
- 新增数据库迁移 v3：联系人/群组更新时间提升到毫秒精度，资料更新单调推进时间戳，修复同秒内更新导致客户端漏刷新问题。
- Flutter 新增中英文 l10n 结构、语言切换设置与主题令牌，主要界面文案接入本地化；新增本地化单测。

### Features (2026-12-27)
- 好友请求/同意/拒绝/删除流程；群成员角色（owner/admin/member）、群改名、移出成员与群主自动转让。
- 媒体消息：`POST /message/media` 上传并发送图片/文件/视频/音频，WebSocket `ServerMessage` 新增媒体私聊/群聊帧，客户端落库并按 `message_type` 分发。
- 服务端已读游标表与 `/message/read` 查询/写入接口，客户端打开会话时上报已读；SQLite 存储与群成员名、媒体展示、发送失败回滚。
- Flutter：启动自动登录、好友申请与资料/删除好友、创建群成员多选、群管理、头像上传、媒体发送/展示、连接状态横幅、默认端口改为 25597。
- 管理面板：统一管理员鉴权中间件与审计日志；新增群聊消息查看/详情/删除 API 与页面。
- 运维：主服务 `/healthz`、`/readyz`、请求 ID/耗时日志、优雅关闭；本地对象存储后端与 `/files/{path}`；内存 SessionManager 过期清理；新增 Dockerfile 与管理服务部署说明。

### Data / Build (2026-12-27)
- 启动自动版本化数据库迁移（PostgreSQL/MySQL v1 基线 + v2 社交/媒体/已读 schema），旧 PostgreSQL 库升级实测通过。
- MySQL 数据层全部改为运行时 SQL，离线编译检查通过（实库运行验证待补）。
- 引入根 `VERSION` 单一版本来源（1.0.2）、`tools/check_version.py` 与 GitHub Actions CI。

### Events / Realtime (2026-12-27)
- 事件协议增加 `actor_user_id`，客户端可消费好友上下线并发出 `OnlineStatusChanged`。
- 服务端事件广播扩展到好友与同群成员，并通过 `redis.events` Pub/Sub 支持跨实例投递（消息广播同样走总线）。
- 事件 ID 单调递增、区分登录/登出事件，事件时间戳统一为毫秒。

### Client Reliability / Storage (2026-12-27)
- 客户端支持启动自动恢复会话、登录失效清理与网络错误保留。
- WebSocket 支持 wss/TLS、指数退避自动重连、连接状态事件与恢复后增量同步；退出/重置彻底清理连接任务。
- SQLite 使用 user_version 顺序迁移，旧 JSON 一次性导入；存储操作迁移到阻塞线程池。
- 头像下载增加超时、大小、类型/魔数、URL 安全校验与缓存清理；同步改为并发受限下载。
- 修复客户端默认服务器端口为 25597，并在主界面展示重连/断开状态。

### Security / Performance (2026-12-27)
- 移除服务端全局业务互斥锁，认证哈希迁移到阻塞线程池，提升并发能力。
- 群聊接口增加成员授权校验；消息/用户名/密码/群名/头像增加输入与大小限制；头像校验文件魔数与安全文件名；内部错误响应脱敏。
- 事件 `event_id` 改为单调递增，退出登录使用独立 `LoginOut` 事件类型。

### Added

- 新增独立 Rust 管理服务 `bin/admin`（`uchat-admin`）与 `admin/` Web 面板模块：同源代理 `/auth`、`/manager` 到主服务内部管理监听，支持管理员登录、在线用户/会话、用户/好友/角色与聊天记录管理；增加 Origin/CSRF 校验与安全响应头。
- 服务端消息增量接口（after）支持 `limit` 参数（默认 500，裁剪到 1..=500）与可选 `after_id` keyset 游标；登录成功下发带 `HttpOnly; SameSite=Lax; Max-Age` 的 `session_id` Cookie。
- 客户端新增 SQLite 本地缓存、增量同步、事件广播、Cookie Jar 会话保持；同步游标使用 `(timestamp, message_id)` 并在单事务中写消息与游标。
- Flutter 端新增 Riverpod 状态管理、主框架/会话/通讯录/我的页面、服务器地址设置与聊天消息组件；消息时间戳统一按毫秒显示。
- 服务端新增配置/安全模块：配置 Debug 脱敏、bcrypt cost 12 透明升级、256-bit 随机会话令牌、登录失败限速、Cookie Secure/清除、session 日志指纹。

### Changed

- 主服务拆分监听：公网端口不再暴露 `/manager/**` 与 `/admin/**`；新增 `[admin]` 内部管理监听（默认 `127.0.0.1:25598`，可禁用），仅信任内部管理监听器上的 `X-Forwarded-For`。
- 清理仓库遗留：移除未加入 workspace 的 `bin/client`、未使用的 `lib/uchat_client/src/ffi` 与 `flutter_rust_bridge` 依赖、空 `event_manager` 模块与未使用的状态模型文件。
- Flutter 登录页与聊天页重构，业务访问改为 repository/provider 结构；新增生成绑定。
- WebSocket 数据通道统一为二进制 `FrameCodec` 帧，服务端/客户端拒绝文本业务帧，并增加帧/消息/事件长度与边界校验。
- 管理后台 `/manager/` 改为仅管理员可访问的只读概览，不再执行写操作或输出原始 session_id。
- SQLite `messages` 主键改为 `(is_group, message_id)` 并自动迁移旧单列主键库，防止私聊/群聊 ID 冲突。

### 安全

- 修复 `/manager/` 未鉴权访问；移除日志中的密码、原始 session 与配置密钥输出；认证错误响应统一脱敏。

### 已知问题

- 阶段 1 P0 已实现并有 Rust 单元测试覆盖，但真实 PostgreSQL/MySQL/WebSocket 集成与 Flutter 完整门禁仍待基础设施与网络环境验证；详见 `docs/iteration-plan.md`。

## [1.0.0] - 2025-07-06

### Added

- 发布第一个正式版本
- 支持 RESTful API 和 WebSocket 长通信连接支持
- 使用 Redis, Mysql 和 Minio。
