# v1.0.3 发布前真机 / 打包冒烟检查清单

本清单覆盖本地 Docker 可自动验证项，以及需要真机/外部凭据的人工验证项。2026-12-31 本地验证结果记录在文末。

## 1. 自动化门禁（本地 / CI）

- [ ] `cargo fmt --all -- --check`
- [ ] `SQLX_OFFLINE=true cargo test --locked --workspace --no-default-features --features postgres,session-redis,cache-redis`
- [ ] `SQLX_OFFLINE=true cargo clippy --locked --workspace --all-targets --no-default-features --features postgres,session-redis,cache-redis -- -D warnings`
- [ ] MySQL feature 编译与 clippy（冻结兼容）
- [ ] `cargo doc -D warnings`、OpenAPI diff、`python3 tools/fix_frb_loader.py`
- [ ] Flutter `flutter analyze` 与 `flutter test`
- [ ] `python3 tools/check_version.py v1.0.3`、`python3 tools/extract_changelog.py 1.0.3`
- [ ] `./tools/upgrade_drill.sh`（v1.0.2 数据库迁移 v1~v6 -> 当前 v1~v13）
- [ ] 备份恢复演练（`deploy/backup.sh` + `deploy/restore.sh`，本地 Docker PostgreSQL）
- [ ] `bash -n deploy/*.sh packaging/**/*.sh`、`node --check` 管理面板脚本

## 2. 服务端 Linux 包

- [ ] 构建 `uchat-server`（PostgreSQL feature）与 `uchat-admin` release 二进制
- [ ] 生成 tarball 与 `.deb` 并安装到临时容器
- [ ] 启动服务后 `/healthz`、`/readyz`、内部管理监听 `/metrics` 返回 200
- [ ] 检查 systemd 单元路径、日志轮转目录与卸载脚本 `--uninstall --purge`

本地 Docker 验证命令示例：

```bash
cargo build --locked --release -p uchat-server --no-default-features --features postgres,session-redis,cache-redis
cargo build --locked --release -p uchat-admin
UCHAT_SKIP_BUILD=1 ./packaging/server/build-tarball.sh x64
UCHAT_SKIP_BUILD=1 ./packaging/server/build-deb.sh amd64 x64
```

## 3. Linux 客户端

- [ ] 在 `flutter-rust-env` Docker 容器内 `flutter build linux --release`
- [ ] 打包 tarball / `.deb` / AppImage
- [ ] 使用 `xvfb-run` 或桌面环境启动应用，确认进程存活且无崩溃日志
- [ ] 登录/会话恢复、聊天发送、本地搜索、媒体缩略图加载

## 4. Android 客户端

- [ ] 使用 release keystore 构建 split-per-abi release APK（`assembleRelease`）
- [ ] 校验 APK 内含 `libuchat_app_native.so`
- [ ] `apksigner verify` 校验签名
- [ ] 真机安装（arm64-v8a / armeabi-v7a / x86_64 模拟器）
- [ ] 登录、WebSocket 聊天、媒体上传进度条与取消、缩略图、本地搜索
- [ ] **JPush 真实推送**：需在 GitHub Secrets 配置 `JPUSH_APPKEY`（并确保极光控制台应用的包名/签名与 APK 一致），在真机注册 registration_id，锁屏/后台收到通知并能点击跳转；如厂商通道需要，在极光控制台配置华为/小米/OPPO/vivo/荣耀密钥。
- [ ] 验证 v3 旧客户端连接服务端收到 426 错误并提示升级（本地 live E2E 已自动覆盖服务端侧）

## 5. Windows 客户端

- [ ] GitHub Actions `windows-latest` 构建 `flutter build windows --release`
- [ ] 生成 portable zip、7-Zip SFX portable exe、Inno Setup 安装版
- [ ] Windows 机器/虚拟机启动 portable exe 与安装版，检查 Rust bridge DLL 加载
- [ ] Windows Authenticode 签名（可选，当前未配置证书）

## 6. v1.0.4 新增功能冒烟（本地 Docker / 流水线）

- [ ] 消息转发：多选多条消息转发到多个好友/群，目标端实时收到且消息类型/内容一致
- [ ] 表情回应：添加/取消回应，气泡聚合数量实时更新；重连后仍可从服务端恢复
- [ ] 收藏/置顶：收藏夹查看/取消收藏，置顶消息栏与弹窗取消置顶
- [ ] 会话内服务端搜索：关键字搜索分页与完整消息查看
- [ ] 群文件/禁言：群文件列表、成员禁言与全员禁言拦截（管理员豁免）
- [ ] 设备管理：查看多设备会话并下线其他设备，当前设备不可下线
- [ ] 通知设置/免打扰/会话静音：推送开关与免打扰保存生效，会话静音期间离线推送被抑制（@提及可绕过会话静音）
- [ ] 媒体预签名直传：MinIO/S3 环境 `direct=true` 直传成功并在 commit 后生成缩略图；本地存储自动回退 multipart

## 7. v1.0.5 新增功能冒烟（本地 Docker / 流水线）

- [ ] 全局搜索：私聊与群聊关键字均可命中，keyset 分页正常，越权会话不出现
- [ ] 消息导出：聊天页导出对话框展示历史并可复制
- [ ] 消息归档：配置 `retention_days` 后旧消息迁入归档表且互动数据清理、归档指标增长
- [ ] 群文件删除：发送者/管理员可删除，普通成员被拒绝，列表隐藏
- [ ] 通知精细设置：私聊/群聊开关与静默时段保存生效，Flutter 设置界面正常显示
- [ ] 推送死信管理：管理员可列出、重试、删除死信
- [ ] 审计日志：敏感操作后管理员可查询到对应记录
- [ ] Windows 可选签名：配置证书 secrets 后安装器与便携版签名有效（未配置时输出 warning 且构建成功）

## 8. 真实环境验证记录（2026-12-31）

- 本地 Docker PostgreSQL：`tools/upgrade_drill.sh` 通过（v1.0.2 迁移 v1~v6 -> 当前 v1~v13，旧数据/索引/死信表/新列/归档与审计表校验通过）。
- 本地 Docker PostgreSQL：`deploy/backup.sh` / `deploy/restore.sh` 备份恢复演练通过（DB 用户/消息/死信 + 本地存储文件 + SHA256 校验）。
- 本地 Docker PostgreSQL + Redis + 本地存储：`cargo test -p uchat_client --test live_e2e` 全部通过（回复/提及/入群审批/公告/搜索/媒体分块上传/进度事件/缩略图/426 协议提示），耗时约 6s。
- 本地 Docker `flutter-rust-env`：`flutter build linux --release` 成功；`xvfb-run` 无头启动 15s 保持运行（exit 124，无崩溃日志）；打包 `dist/Uchat_1.0.3_linux-x64.tar.gz` 成功。
- 本地 k6 v2.4.0 基线（Docker PostgreSQL 16 + Redis 7 + 本地存储）：HTTP 10 VUs 158.4 req/s，p95 1.66ms / p99 2.01ms，0 错误；WS 5 VUs 491 条私聊消息，490 ACK，0% checks 失败。
- 本地 `uchat-server`：`/healthz`、内部管理 `/metrics`（请求/WS/消息/广播/媒体指标）、OpenAPI 版本 1.0.3 实测通过。
- Android：本地 Docker 已准备 Flutter/Rust/Android 工具链并尝试构建 APK；因容器内 Gradle 依赖缓存不完整/网络受限，APK 构建与 `apksigner` 校验交由 GitHub Actions `client-android` job（已加入 `apksigner verify`）。真实 JPush 推送仍缺 `JPUSH_APPKEY` 与厂商通道凭据，需在配置 secret 后真机验证。
- Windows：需由 `windows-latest` 发布流水线或 Windows 机器执行启动冒烟（当前 Linux 环境无法运行 Windows GUI）。

## 8. v1.1.0 客户端交互冒烟

- [ ] 会话页顶部显示搜索条，右上角仅一个 `+` 菜单；菜单包含“发起群聊 / 添加好友 / 加入群聊”；
- [ ] 通讯录顶部显示“新的朋友 / 添加好友 / 我的群聊 / 加入群聊”快捷入口，待处理申请显示角标；
- [ ] “新的朋友”页面可切换全部/待处理/我发出的/历史记录，同意/拒绝后待处理消失、历史记录出现状态与时间；
- [ ] “添加好友”页面展示可复制的我的用户 ID；输入 ID 可预览资料并发送申请；已是好友/等待验证/对方已申请等状态提示正确；
- [ ] “加入群聊”页面输入群号可预览群名称与成员人数，提交申请后显示等待审批；已在群内显示进入群聊；
- [ ] “我的群聊”可搜索、进入群资料与群聊；“创建群聊”支持搜索好友、勾选成员并进入新群；
- [ ] 聊天页点击标题进入好友资料/群资料；右上角“更多”菜单包含导出消息、消息免打扰、聊天信息；置顶条进入独立置顶消息页；
- [ ] 群资料页可查看/编辑公告（管理员）、成员预览、全员禁言开关、群文件、入群审批；群成员页支持搜索、禁言、角色、移出；
- [ ] 统一搜索页按全部/联系人/群聊/消息记录筛选，数字查询可跳转加好友/加群；断网时提示仅本地结果；
- [ ] 我的页分组入口均可进入对应子页面：资料编辑、账号与安全（修改密码/设备管理）、通知设置、收藏夹、服务器与语言、诊断日志、关于；
- [ ] Linux/Android/Windows 至少各完成一轮登录、会话、通讯录、搜索、群资料与设置页面冒烟。
