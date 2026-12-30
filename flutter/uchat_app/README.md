# Uchat Flutter App

Uchat 的 Flutter 客户端，通过 `flutter_rust_bridge` 2.13.0 调用 Rust 客户端核心（`lib/uchat_client` + `crate/uchat_model`）。

## 目录说明

- `lib/main.dart`：应用入口，当前进入登录页。
- `lib/screens/`：登录、主框架、会话/通讯录/我的、聊天页与服务器设置。
- `lib/providers/`：Riverpod 状态与事件流订阅。
- `lib/repositories/`：对 FRB API 的封装（本地数据目录、消息解析等）。
- `lib/services/`：`shared_preferences` 设置存储、极光 JPush 推送服务（`push_service.dart`）与共享日志/诊断入口（`log_service.dart`）。
- `lib/widgets/`：通用组件。
- `lib/src/rust/`：FRB 生成的 Dart 绑定，**不要手改**。
- `rust/`：FRB 桥接 crate（根 workspace 成员，共享根 `Cargo.lock`），入口 `src/api.rs`；`src/frb_generated.rs` 为生成文件。
- `test/`：Flutter widget/单元测试。

## 开发命令

建议使用项目约定的 Docker 镜像（宿主机当前可能没有 Flutter）：

```bash
docker run --rm -v "$PWD"/../..:/workspace -w /workspace/flutter/uchat_app \
  flutter-rust-env:ubuntu24.04-3.50.3 bash -lc \
  'flutter pub get && flutter analyze && flutter test'
```

修改 `rust/src/api.rs` 或客户端共享模型后，需要重新生成绑定（`flutter/uchat_app/rust` 已并入根 workspace，生成后从仓库根执行 `cargo fmt --all`）：

```bash
cd flutter/uchat_app
flutter_rust_bridge_codegen generate
cd ../..
python3 tools/fix_frb_loader.py --fix
```

## 日志与诊断

Rust 桥接在初始化客户端时把日志写入 `<app data>/logs/uchat.log`（可用 `UCHAT_LOG_DIR` 覆盖），并暴露 `log_message` / `diagnostics_log_path` / `diagnostics_log_tail`。Flutter `LogService` 负责转发 UI 异常与日志；个人页“诊断日志”可查看日志路径和脱敏后的尾部内容。服务端/管理服务默认分别写 `logs/uchat-server.log` / `logs/uchat-admin.log`，支持 `UCHAT_LOG_*` 环境变量与 `[log]` 配置。

构建 Linux/Windows/Android 发布版时，`rust_builder` 通过 cargokit 自动编译并打包 Rust bridge（`libuchat_app_native.so` / `uchat_app_native.dll`）。Linux 打包脚本位于仓库 `packaging/linux/`，Windows 在 `packaging/windows/`，Android 使用 `packaging/android/collect-apks.sh`；完整发布与安装说明见 `docs/deployment.md` 与 `docs/release-process.md`。

## 推送（极光 JPush）

中国 Android 环境无法依赖 Google FCM，客户端使用极光 JPush 统一推送（一个 SDK 聚合华为/小米/OPPO/vivo/荣耀等厂商通道与 iOS APNs），服务端 `[push].provider = "jpush"` 通过极光 REST API 下发。

- 运行/构建时注入：`--dart-define=JPUSH_APP_KEY=<极光 AppKey>`；可选 `--dart-define=JPUSH_CHANNEL=developer-default`、`--dart-define=JPUSH_PRODUCTION=true`。
- Android 原生占位符：`-PJPUSH_APPKEY=<极光 AppKey>` 或环境变量 `JPUSH_APPKEY`（`android/app/build.gradle.kts` 读取），包名需与极光控制台一致（当前 `com.uchat.uchat_app`）；Android 13+ 已声明 `POST_NOTIFICATIONS`，初始化时会请求权限。
- iOS：在 Xcode 开启 Push Notifications 与 Background Modes（Remote notifications），并在极光控制台配置 APNs 证书/密钥；`Info.plist` 已声明 `UIBackgroundModes=remote-notification`。
- 华为/小米/OPPO/vivo/荣耀等厂商通道：在极光控制台开启对应厂商通道并按厂商要求配置应用签名/密钥；如极光插件文档要求额外厂商插件依赖，在 Android 工程中按需补充。
- 未配置或非移动平台（如 Linux 桌面）会自动跳过 SDK 初始化；登录后注册 `registration_id`，重连刷新，退出登录先注销 token。

完整环境说明、已知限制与文档规则见仓库根目录 `docs/development.md` 与 `docs/README.md`。当前实时消息协议存在已知问题，见 `docs/iteration-plan.md` 的 `ISSUE-001`。
