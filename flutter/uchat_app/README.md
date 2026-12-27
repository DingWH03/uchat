# Uchat Flutter App

Uchat 的 Flutter 客户端，通过 `flutter_rust_bridge` 2.11.1 调用 Rust 客户端核心（`lib/uchat_client` + `crate/uchat_model`）。

## 目录说明

- `lib/main.dart`：应用入口，当前进入登录页。
- `lib/screens/`：登录、主框架、会话/通讯录/我的、聊天页与服务器设置。
- `lib/providers/`：Riverpod 状态与事件流订阅。
- `lib/repositories/`：对 FRB API 的封装（本地数据目录、消息解析等）。
- `lib/services/`：`shared_preferences` 设置存储。
- `lib/widgets/`：通用组件。
- `lib/src/rust/`：FRB 生成的 Dart 绑定，**不要手改**。
- `rust/`：FRB 桥接 crate（独立 Cargo workspace），入口 `src/api.rs`；`src/frb_generated.rs` 为生成文件。
- `test/`：Flutter widget/单元测试。

## 开发命令

建议使用项目约定的 Docker 镜像（宿主机当前可能没有 Flutter）：

```bash
docker run --rm -v "$PWD"/../..:/workspace -w /workspace/flutter/uchat_app \
  flutter-rust-env:ubuntu24.04-3.50.3 bash -lc \
  'flutter pub get && flutter analyze && flutter test'
```

修改 `rust/src/api.rs` 或客户端共享模型后，需要重新生成绑定：

```bash
cd flutter/uchat_app
flutter_rust_bridge_codegen generate
```

构建 Linux 版本可使用 `./build.sh`（需要本机/容器具备 Flutter Linux 桌面依赖与 Rust 工具链）。

完整环境说明、已知限制与文档规则见仓库根目录 `docs/development.md` 与 `docs/README.md`。当前实时消息协议存在已知问题，见 `docs/iteration-plan.md` 的 `ISSUE-001`。
