# 发布流程（v1.1.0 及后续版本）

## 版本兼容与旧 Release 清理

发布前后执行 `python3 tools/version_info.py --markdown` 生成兼容矩阵（Release 工作流自动追加到 release notes）；正式发布新版本并验证后执行 `python3 tools/prune_releases.py --keep 1 --apply` 清理旧 Release（保留 git tag）。完整策略见 [wiki/versioning.md](wiki/versioning.md)。

## 1. 版本与 tag

- 唯一版本来源为根 `VERSION`（当前 `1.1.0`）；`tools/check_version.py` 同时校验所有 Cargo package、Flutter `pubspec.yaml` 与 `flutter/uchat_app/rust`。
- 发布 tag 格式：`vMAJOR.MINOR.PATCH`（例如 `v1.1.0`）；推送 `v*` tag 会触发 `.github/workflows/release.yml`。
- `CHANGELOG.md` 必须有对应发布版本段落（当前 `## [1.1.0]`），发布 job 会用 `tools/extract_changelog.py` 生成 Release notes。

```bash
python3 tools/check_version.py v1.1.0
python3 tools/extract_changelog.py 1.1.0
```

## 2. 发布流水线

`Release` 工作流：

1. `version-check`：校验 tag 格式、`VERSION`/包版本一致、CHANGELOG 段落、FRB loader stem。
2. `quality`：复用 `ci.yml`（fmt、check、test、clippy、doc、OpenAPI diff、Flutter analyze/test）。
3. `server-linux`：构建 Linux `uchat-server`（PostgreSQL 默认 feature）+ `uchat-admin`，生成 tarball 与 `.deb`。
4. `client-linux`：构建 Flutter Linux release，生成 portable tarball、AppImage、`.deb`。
5. `client-windows`：构建 Flutter Windows release，生成 portable zip、单文件 portable exe（7-Zip SFX）与 Inno Setup 安装版。
6. `client-android`：构建 split-per-abi release APK，校验 APK 内含 `libuchat_app_native.so` 并重命名到 `dist/`。
7. `publish`：校验全部资产、生成 `SHA256SUMS`、提取 Changelog 并创建 **draft** GitHub Release（人工检查后发布）。

产物命名见 [deployment.md](deployment.md) §8。

## 3. 必需的仓库 Secrets（可选但推荐）

| Secret | 用途 |
|--------|------|
| `ANDROID_KEYSTORE_BASE64` | release keystore 文件的 base64 |
| `ANDROID_KEYSTORE_PASSWORD` | keystore 密码 |
| `ANDROID_KEY_ALIAS` | key alias |
| `ANDROID_KEY_PASSWORD` | key 密码 |
| `JPUSH_APPKEY` | 极光 JPush AppKey（同时传给 Android manifest 与 Dart define） |
| `GPG_PRIVATE_KEY` | ASCII-armored GPG 发布签名私钥（加密保存于私有 `keys` 仓库） |
| `GPG_PASSPHRASE` | GPG 私钥口令 |

若 Android keystore secrets 未配置，流水线会回退到 debug 签名并在日志中警告，便于内部测试；**正式对外分发 APK 前应配置 release keystore**。Windows 安装包当前未做 Authenticode 签名（可在 Windows runner 用证书签名后补充）。

GPG 签名配置后 `publish` job 会生成 `SHA256SUMS.asc` 并导出 `uchat-release-signing.asc` 公钥到 Release Assets，用户可校验：

```bash
gpg --import uchat-release-signing.asc
gpg --verify SHA256SUMS.asc SHA256SUMS
sha256sum -c SHA256SUMS
```

若未配置 `GPG_PRIVATE_KEY`，流水线会警告并跳过签名（仍生成 `SHA256SUMS`）。

## 4. 本地打包与冒烟检查

```bash
# 版本/tag/生成文件
python3 tools/check_version.py v1.1.0
python3 tools/fix_frb_loader.py

# Linux 客户端
cd flutter/uchat_app
flutter --no-version-check pub get --enforce-lockfile
flutter --no-version-check build linux --release
cd ../..
./packaging/linux/build-tarball.sh x64
./packaging/linux/build-deb.sh amd64 x64
./packaging/linux/build-appimage.sh x64

# 服务端（在已安装 Rust 的 Linux 环境）
SQLX_OFFLINE=true cargo build --locked --release -p uchat-server \
  --no-default-features --features postgres,session-redis,cache-redis
SQLX_OFFLINE=true cargo build --locked --release -p uchat-admin
UCHAT_SKIP_BUILD=1 ./packaging/server/build-tarball.sh x64
UCHAT_SKIP_BUILD=1 ./packaging/server/build-deb.sh amd64 x64
```

检查项：

- `bash -n deploy/install-server.sh packaging/**/*.sh`
- `python3 tools/check_release_assets.py dist`（在 CI 汇总全部平台资产后）
- 在临时容器验证 tarball/deb 的安装与 `--uninstall --purge`

## 5. 升级、兼容与发布前检查（v1.1.0）

- 数据库迁移：PostgreSQL v1~v13（v7 回复/提及/公告/推送租约，v8 推送死信表，v9 表情回应/收藏/置顶/群禁言/通知偏好/会话静音）；升级前先按 [backup-restore.md](backup-restore.md) 备份。
- 升级演练：`./tools/upgrade_drill.sh` 会在本地 Docker PostgreSQL 中模拟 v1.0.2（迁移 v1~v6）并启动当前服务端应用至最新迁移（当前 v1~v13），校验旧数据、索引与新增表/字段。
- 协议兼容：协议为 v5；旧协议客户端发送帧或握手时服务端返回 426（HTTP）/ `ServerMessage::Error { code: 426 }`（WS）并提示升级，需同步发布新版客户端。
- 真机/打包冒烟：见 [real-device-checklist.md](real-device-checklist.md)。Android 真机 JPush 推送需要 GitHub Secret `JPUSH_APPKEY` 与极光控制台的包名/签名/厂商通道配置；Windows 启动冒烟由 `windows-latest` 流水线执行。
- 监控：部署前可参考 [operations.md](operations.md) 与 `deploy/monitoring/` 配置 Prometheus 告警（5xx/P99/推送积压/死信）。

## 6. 发布 v1.1.0 步骤

当前仓库本地已准备代码与流水线；因为未执行 push，需要维护者在确认后执行：

```bash
# 确认当前分支与版本
git status
python3 tools/check_version.py v1.1.0

# 同步到远端并推送 tag（会触发 Release 工作流；请确认 origin 权限）
git push origin master
git tag -f -a v1.1.0 -m "Uchat v1.1.0"
git push -f origin v1.1.0
```

工作流完成后在 GitHub Releases 草稿中检查资产/签名/Changelog，再点击 Publish release。Android/GPG 签名密钥与 GitHub Actions secrets 已由维护者本地生成并配置；私钥集中保存在私有 `keys` 仓库的 `uchat/` 目录（不要复制到公开仓库）。
