# Uchat 服务端部署与客户端安装手册

本文覆盖 Uchat v1.0.2 的服务端部署、配置、systemd 运维、升级/卸载与客户端安装。发布产物由 GitHub Actions `Release` 工作流在推送 `v*` tag 时生成并校验 SHA256，详见 [release-process.md](release-process.md)。

## 1. 部署形态

| 形态 | 适用场景 | 产物 |
|------|----------|------|
| Debian/Ubuntu 包 | 单机生产、快速升级/卸载 | `uchat-server_<version>-1_amd64.deb` |
| curl 一键脚本 | 全新主机、希望自动安装 systemd 服务 | `install-server.sh` + 发布 tarball |
| 便携 tarball | 离线/自定义目录、非 Debian 系统 | `uchat-server_<version>_linux-x64.tar.gz` |
| Docker | 已有容器平台/编排 | `docker/Dockerfile.server`、`docker/Dockerfile.admin` |

服务端包含两个进程：

- `uchat-server`：公网 REST + WebSocket API（默认 `0.0.0.0:25597`），内部管理 API（默认 `127.0.0.1:25598`），启动自动执行数据库迁移。
- `uchat-admin`：管理面板静态文件与同源代理（默认 `127.0.0.1:25600`，仅代理白名单 `/auth/*`、`/manager/**`）。

默认发布二进制使用 **PostgreSQL** feature；MySQL 支持在源码中通过 `--features mysql,session-redis,cache-redis` 构建（见 §7）。

### 1.1 前置依赖

- 操作系统：Linux x86_64（amd64），systemd 发行版推荐 Debian 12 / Ubuntu 22.04+。
- 数据库：PostgreSQL 14+（发布包默认支持；当前仅维护 PostgreSQL，MySQL feature 冻结兼容）。
- Redis 6+：会话、缓存、跨实例事件广播（对应 `[redis.sessions]` / `[redis.events]` / `[redis.cache]`）。
- 对象存储：S3/MinIO/Silo；单机开发也可设置 `[local].enabled = true` 使用本地磁盘。
- 反向代理：Nginx/Caddy，用于 HTTPS/WSS 与暴露管理面板（建议仅内网/VPN 访问）。
- 防火墙：仅暴露 443/80（由反向代理转发到 `25597`）与受控的管理入口；`25598` 不得暴露公网。

## 2. 配置 `/etc/uchat/config.toml`

首次安装会生成模板 `/etc/uchat/config.toml`（权限 `0640`，属主 `root:uchat`），**修改凭据后**再启动服务。字段以 `config.toml.example` 和 `bin/server/src/config/model.rs` 为准。

关键配置：

```toml
[database]
type = "postgres" # 发布包仅支持 postgres；MySQL 需从源码以 mysql feature 构建
url = "postgresql://uchat:CHANGE_ME@127.0.0.1:5432/uchat"

[server]
address = "127.0.0.1:25597" # 若直接对外可设 0.0.0.0:25597，推荐经反向代理
cookie_secure = true        # HTTPS 反代后必须 true
session_expire_secs = 7200

[admin]
enabled = true
address = "127.0.0.1:25598" # 仅内部管理 API，不暴露公网
```

- `[minio]` 配置 S3/MinIO endpoint、access/secret、bucket 与公开访问 `base_url`；若使用本地存储，设置 `[local].enabled = true`、`storage_dir = "/var/lib/uchat/data"`，并让 `[minio].base_url` 指向 `https://你的域名/files` 或 `http://127.0.0.1:25597/files`。
- `[redis.*]` 分别配置 sessions/events/cache；三个 URL 可以指向不同 DB 序号。
- `[push]` 可关闭或选 `webhook` / `jpush`；中国 Android 推荐 `provider = "jpush"`，并填 `jpush_app_key` / `jpush_master_secret`，客户端编译时配置相同 `JPUSH_APP_KEY`。
- `[log]` 控制持久化日志目录（systemd 默认环境变量 `UCHAT_LOG_DIR=/var/log/uchat` 会覆盖目录）；支持 `UCHAT_LOG_LEVEL/RUST_LOG`、轮转大小、保留文件数与天数。
- 文件权限：`sudo chown root:uchat /etc/uchat/config.toml && sudo chmod 0640 /etc/uchat/config.toml`；切勿把真实配置提交到 Git。

### 2.1 反向代理示例（Nginx）

```nginx
server {
  listen 443 ssl http2;
  server_name chat.example.com;
  ssl_certificate     /etc/letsencrypt/live/chat.example.com/fullchain.pem;
  ssl_certificate_key /etc/letsencrypt/live/chat.example.com/privkey.pem;

  location / {
    proxy_pass http://127.0.0.1:25597;
    proxy_http_version 1.1;
    proxy_set_header Host $host;
    proxy_set_header X-Real-IP $remote_addr;
    proxy_set_header X-Forwarded-For $proxy_add_x_forwarded_for;
    proxy_set_header X-Forwarded-Proto $scheme;
    proxy_set_header Upgrade $http_upgrade;
    proxy_set_header Connection "upgrade"; # /auth/ws WebSocket
    proxy_read_timeout 300s;
    client_max_body_size 64m; # 媒体上传
  }
}
```

管理面板由 `uchat-admin` 的 `127.0.0.1:25600` 提供，建议单独绑定内网域名/VPN 或再加一层 Basic Auth/IP 限制：

```nginx
server {
  listen 443 ssl http2;
  server_name admin.chat.example.com;
  # 限制来源 IP/VPN，再 proxy_pass http://127.0.0.1:25600;
}
```

## 3. 方式 A：.deb 安装（推荐 Debian/Ubuntu）

```bash
# 下载发布目录的 deb（或通过 CI 产物/Release Assets）
sudo apt install ./uchat-server_1.0.2-1_amd64.deb

# 1) 编辑凭据
sudo editor /etc/uchat/config.toml
# 2) 启用并启动
sudo systemctl enable --now uchat-server uchat-admin
# 3) 检查
curl http://127.0.0.1:25597/healthz
curl http://127.0.0.1:25600/healthz
```

包内文件：

- `/usr/bin/uchat-server`、`/usr/bin/uchat-admin`
- `/lib/systemd/system/uchat-server.service`、`uchat-admin.service`
- `/usr/share/uchat/config.toml.example`、`/usr/share/doc/uchat-server/LICENSE`

`postinst` 创建系统用户/组 `uchat`、`/var/lib/uchat`、`/var/log/uchat` 与 `/etc/uchat/config.toml` 模板；不会覆盖已存在的配置。

### 卸载/清理

```bash
sudo apt remove uchat-server     # 停止/禁用服务并删除程序与 unit，保留 /etc/uchat、/var/lib/uchat、/var/log/uchat
sudo apt purge uchat-server      # 额外删除配置、数据、日志与 uchat 用户/组
```

升级时直接安装新版本 deb：

```bash
sudo apt install ./uchat-server_1.0.3-1_amd64.deb
sudo systemctl restart uchat-server uchat-admin
```

## 4. 方式 B：curl 一键安装脚本

脚本会从 GitHub Release 下载 `uchat-server_<version>_linux-x64.tar.gz`，使用同目录 `SHA256SUMS` 校验，再安装到系统路径与 `/etc/systemd/system` 并创建用户/目录：

```bash
# 默认安装 v1.0.2（不带配置时仅安装模板，不自动启动）
curl -fsSL https://raw.githubusercontent.com/DingWH03/uchat/v1.0.2/deploy/install-server.sh | sudo bash

# 已有配置并立即启用启动
curl -fsSL https://raw.githubusercontent.com/DingWH03/uchat/v1.0.2/deploy/install-server.sh \
  | sudo bash -s -- --version 1.0.2 --config /path/to/config.toml --enable
```

本地离线安装：

```bash
tar -xzf uchat-server_1.0.2_linux-x64.tar.gz
cd uchat-server_1.0.2_linux-x64
sudo ./install-server.sh --config /path/to/config.toml --enable
```

支持选项：`--version`、`--arch x64|arm64`、`--archive <tarball>`、`--config <file>`、`--enable`、`--no-start`、`--skip-checksum`（仅本地测试）、`--uninstall`、`--purge`。

卸载：

```bash
curl -fsSL https://raw.githubusercontent.com/DingWH03/uchat/v1.0.2/deploy/install-server.sh \
  | sudo bash -s -- --uninstall          # 保留配置/数据/日志
# 或彻底清理
curl -fsSL https://raw.githubusercontent.com/DingWH03/uchat/v1.0.2/deploy/install-server.sh \
  | sudo bash -s -- --uninstall --purge
```

## 5. 方式 C：便携 tarball 手工部署

```bash
tar -xzf uchat-server_1.0.2_linux-x64.tar.gz
cd uchat-server_1.0.2_linux-x64
sudo install -m0755 bin/uchat-server /usr/bin/uchat-server
sudo install -m0755 bin/uchat-admin /usr/bin/uchat-admin
sudo install -m0644 systemd/uchat-server.service /etc/systemd/system/
sudo install -m0644 systemd/uchat-admin.service /etc/systemd/system/
sudo install -d -o root -g uchat -m0750 /etc/uchat
sudo install -m0640 config.toml.example /etc/uchat/config.toml
sudo systemctl daemon-reload
sudo systemctl enable --now uchat-server uchat-admin
```

无 systemd 时可手动启动（前台/由进程管理器托管）：

```bash
CONFIG_PATH=/etc/uchat/config.toml UCHAT_LOG_DIR=/var/log/uchat /usr/bin/uchat-server
UCHAT_ADMIN_LISTEN=127.0.0.1:25600 UCHAT_ADMIN_UPSTREAM=http://127.0.0.1:25598 \
  UCHAT_LOG_DIR=/var/log/uchat /usr/bin/uchat-admin
```

## 6. 方式 D：Docker（可选）

仓库提供 `docker/Dockerfile.server` 与 `docker/Dockerfile.admin`，从仓库根构建：

```bash
docker build -f docker/Dockerfile.server -t uchat-server:1.0.2 .
docker build -f docker/Dockerfile.admin -t uchat-admin:1.0.2 .

docker run -d --name uchat-server --restart unless-stopped \
  -p 127.0.0.1:25597:25597 -p 127.0.0.1:25598:25598 \
  -v /etc/uchat/config.toml:/app/config.toml:ro \
  -v uchat-data:/var/lib/uchat -v uchat-logs:/var/log/uchat \
  uchat-server:1.0.2

docker run -d --name uchat-admin --restart unless-stopped --network host \
  -e UCHAT_ADMIN_UPSTREAM=http://127.0.0.1:25598 \
  uchat-admin:1.0.2
```

容器内默认 `UCHAT_LOG_DIR=/var/log/uchat`；数据库/Redis/MinIO 地址需从容器可访问，可通过 `docker-compose.yml` 启动本地依赖或连接外部服务。生产环境请将配置文件只读挂载并限制管理端口暴露。

## 7. 运维、日志与排障

```bash
sudo systemctl status uchat-server uchat-admin
sudo journalctl -u uchat-server -u uchat-admin -f
sudo tail -f /var/log/uchat/uchat-server.log /var/log/uchat/uchat-admin.log
curl -fsS http://127.0.0.1:25597/healthz
curl -fsS http://127.0.0.1:25597/readyz   # 检查 DB/会话/缓存
```

- 日志默认 5 MiB 轮转、保留 5 个文件/7 天（可改 `[log]` 或 `UCHAT_LOG_*`）；日志读取工具/客户端诊断会对常见密钥脱敏，但仍不要主动写入密码/token。
- 服务启动自动执行 `bin/server/migrations/postgres`（或 mysql）迁移并记录 `_uchat_migrations`；升级前先备份数据库。
- 健康检查 `/readyz` 失败时依次检查数据库连通性、Redis、MinIO/S3、配置路径与权限。
- 监控指标：内部管理监听（默认 `127.0.0.1:25598`）提供 Prometheus 文本格式 `GET /metrics`（HTTP 计数/延迟、WS 连接/帧、消息/广播、推送积压、媒体上传），仅供内网采集，不挂载到公网端口。
- 推送队列：PostgreSQL 迁移 v7 为 `push_outbox` 增加租约字段，worker 使用 `FOR UPDATE SKIP LOCKED` 领取任务，多实例部署不会重复消费且过期租约自动回收。
- 修改配置后：`sudo systemctl restart uchat-server uchat-admin`。

### 数据目录与备份

- 配置：`/etc/uchat/config.toml`
- 本地文件存储/运行数据：`/var/lib/uchat/`（默认本地存储 `./data` 对应 `/var/lib/uchat/data`）
- 日志：`/var/log/uchat/`
- 备份：使用 `deploy/backup.sh`（PostgreSQL `pg_dump -Fc` + 本地存储归档 + SHA256 + 保留策略）与 `deploy/restore.sh` 恢复脚本，详见 [backup-restore.md](backup-restore.md)；`/etc/uchat/config.toml` 含凭据请加密保存。
- 监控与告警：见 [operations.md](operations.md) 与 `deploy/monitoring/`（Prometheus 抓取内部管理口 `/metrics`，含 5xx/P99/推送积压/死信/媒体拒绝告警）。

### MySQL 部署（冻结兼容，非主维护路径）

发布包默认使用 PostgreSQL。若需 MySQL，从源码构建并替换二进制（或使用自己的打包流程）：

```bash
SQLX_OFFLINE=true cargo build --release -p uchat-server \
  --no-default-features --features mysql,session-redis,cache-redis
SQLX_OFFLINE=true cargo build --release -p uchat-admin
```

将 `config.toml` 的 `[database]` 设为 `type = "mysql"` 与 `mysql://user:pass@host:3306/uchat`；启动时会自动执行 MySQL 迁移 v1~v7。构建脚本也可通过环境变量 `UCHAT_SERVER_FEATURES=mysql,session-redis,cache-redis` 重新生成 tarball/deb。

## 8. 客户端安装（Linux / Windows / Android）

Release Assets 命名：

| 平台 | 产物 | 安装方式 |
|------|------|----------|
| Linux | `Uchat_<ver>_linux-x86_64.AppImage` | `chmod +x` 后直接运行（需 FUSE 或 `--appimage-extract-and-run`） |
| Linux | `Uchat_<ver>_linux-x64.tar.gz` | 解压 `Uchat/` 后执行 `./Uchat/uchat` |
| Linux | `Uchat_<ver>-1_amd64.deb` | `sudo apt install ./Uchat_<ver>-1_amd64.deb`，`apt remove/purge uchat` 卸载 |
| Windows | `Uchat_<ver>_windows-x64-portable.zip` | 解压后运行 `uchat_app.exe` |
| Windows | `Uchat_<ver>_windows-x64-portable.exe` | 单文件便携版，双击运行（7-Zip SFX 解压到临时目录） |
| Windows | `Uchat_<ver>_windows-x64-setup.exe` | Inno Setup 安装版，可在“应用和功能”卸载 |
| Android | `Uchat_<ver>_android-arm64-v8a.apk` 等 | 允许未知来源后安装；正式发布建议使用 keystore 签名 |

发布目录同时包含 `SHA256SUMS`、`SHA256SUMS.asc` 与 `uchat-release-signing.asc`，下载后可校验：

```bash
sha256sum -c SHA256SUMS
gpg --import uchat-release-signing.asc
gpg --verify SHA256SUMS.asc SHA256SUMS
```

Linux 客户端默认服务器地址 `http://127.0.0.1:25597`，可在登录页右下角“服务器设置”修改为你的 HTTPS 域名；客户端本地会话保存在数据目录加密文件（AES-256-GCM），日志位于数据目录 `logs/uchat.log`，个人页“诊断日志”可查看脱敏尾部。

发布前本地构建命令：

```bash
# Linux 桌面
cd flutter/uchat_app
flutter --no-version-check pub get --enforce-lockfile
flutter --no-version-check build linux --release
cd ../..
./packaging/linux/build-tarball.sh x64
./packaging/linux/build-deb.sh amd64 x64
./packaging/linux/build-appimage.sh x64

# Windows（在 Windows 主机/CI 上）
cd flutter/uchat_app
flutter --no-version-check pub get --enforce-lockfile
flutter --no-version-check build windows --release
cd ../..
pwsh ./packaging/windows/build-windows.ps1

# Android（需 Android SDK/NDK 与 Rust Android targets）
cd flutter/uchat_app
flutter --no-version-check build apk --release --split-per-abi
cd ../..
./packaging/android/collect-apks.sh
```
