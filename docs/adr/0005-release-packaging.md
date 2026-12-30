# ADR-0005: 客户端与服务端发布产物形态

- 状态：Accepted
- 日期：2026-12-30
- 相关文档/代码：`packaging/`、`deploy/install-server.sh`、`.github/workflows/release.yml`、`docker/Dockerfile.*`、`docs/deployment.md`、`docs/release-process.md`

## 背景

v1.0.2 已具备完整功能，但此前只有 Dockerfile 与手工命令，缺少可交付的客户端安装包、服务端系统级安装/卸载方式与统一发布流水线。不同平台用户习惯不同：

- Linux 桌面需要 AppImage、deb 与免安装 tarball；
- Windows 需要免安装便携版（zip/单文件 exe）与向导安装版；
- Android 需要可直接安装的 APK，并支持极光推送与正式签名；
- 服务端需要单机 Linux 上可重复、可卸载的部署方式（systemd、deb、curl 脚本或 tarball），同时保留 Docker 部署。

## 决策

1. **服务端**：
   - 以 systemd 单机部署为一等公民：提供 `uchat-server.service` / `uchat-admin.service`、`uchat-server_<ver>_linux-x64.tar.gz`、`uchat-server_<ver>-1_amd64.deb` 与 `deploy/install-server.sh`（支持 `--archive`、`--config`、`--enable`、`--uninstall`、`--purge`、SHA256 校验）。
   - 默认发布二进制使用 PostgreSQL feature（与默认配置一致）；MySQL 通过 `UCHAT_SERVER_FEATURES=mysql,...` 从源码构建，文档明确说明，避免发布包同时携带无法在单二进制内共存的 sqlx 枚举类型映射。
   - `.deb` 的 `postinst` 仅创建 `uchat` 用户/目录/默认配置，不自动启动未配置的服务；`apt remove` 保留配置/数据/日志，`apt purge` 清理全部。
   - 继续维护 Dockerfile 作为容器化部署方式。
2. **Linux 客户端**：通过 cargokit 在 Flutter 构建时自动编译并打包 `libuchat_app_native.so`；生成 AppImage、deb 与 portable tarball，统一使用 `packaging/common/uchat.desktop` 与 `uchat.png`。
3. **Windows 客户端**：新增 Flutter Windows runner；打包 portable zip、7-Zip SFX 单文件便携 exe 与 Inno Setup 安装版，并自动打包 MSVC runtime DLL。
4. **Android 客户端**：沿用现有 Flutter Android 工程，增加 release keystore 环境变量签名支持、`collect-apks.sh` 校验 APK 含 `libuchat_app_native.so` 并统一命名；未配置 keystore 时允许 debug 签名回退并警告。
5. **自动化**：`.github/workflows/release.yml` 在 `v*` tag 上执行版本/CHANGELOG/FRB 校验、复用 CI 质量门禁、构建全部平台产物、校验资产、生成 `SHA256SUMS` 并创建 draft GitHub Release。`CHANGELOG.md` 新增 `1.0.2` 段供 release notes 使用。
6. **FRB loader stem**：由于 FRB 2.13 codegen 在虚拟 workspace 中会退化出 `stem: UNKNOWN`，增加 `tools/fix_frb_loader.py --fix` 与只读检查脚本；发布/CI 检查修正结果。

## 备选方案

| 方案 | 优点 | 缺点/风险 |
|------|------|-----------|
| A. 多形态产物 + systemd 优先（采用） | 覆盖离线/在线/包管理/容器；符合 rsterm 客户端发布经验；可卸载可验证 | 产物数量多，需维护打包脚本与 CI |
| B. 只发布 Docker 镜像 | 部署环境一致 | 单机用户需要先安装 Docker，systemd/curl 用户不友好；数据库/存储仍需额外编排 |
| C. 只发布源码 | 维护简单 | 不符合“发布 v1.0.2 可直接使用”的目标，用户体验差 |

## 后果

- 需要维护签名 secrets（Android keystore、GPG 发布签名、可选 JPush AppKey）；私钥集中归档在私有 keys 仓库的 `uchat/` 目录并在 GitHub Actions 配置 secrets；未配置 Android keystore 时回退 debug 签名并警告。
- Windows 安装包暂未做 Authenticode 签名，可在后续安全加固阶段补充。
- 发布包默认服务端仅含 PostgreSQL；MySQL 用户需按文档自建或设置环境变量重新打包。

## 验证

- 本地实机/容器验证：Linux 客户端 `flutter build linux --release`（cargokit 自动打包 Rust 库）、tarball/deb/AppImage 生成；服务端 tarball/deb 生成、`install-server.sh` 安装/卸载/清理、deb `dpkg` 安装与 purge；`bash -n` 检查脚本。
- CI 发布流水线：`quality` 复用 `ci.yml`；所有平台 job 成功后会校验预期资产并生成 `SHA256SUMS`。
- 真机验证（需发布后/真实设备）：Windows 安装/卸载、Android 真机安装与极光推送、AppImage 在目标发行版运行；未在本机 Linux 环境验证的项目在文档/发布说明中明确标注。
