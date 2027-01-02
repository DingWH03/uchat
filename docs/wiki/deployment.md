# Uchat 详细部署 Wiki

本文是 Uchat 服务端与客户端的完整部署手册，覆盖宿主机/容器环境、已有 PostgreSQL/Redis/RustFS 复用、Docker Compose、OpenResty 反向代理、1Panel 证书、HTTPS/WSS、客户端安装、备份恢复、升级回滚、监控告警与排障。适用于 Uchat `v1.0.5` 及之后版本；示例中的域名、IP、账号、密码、容器名均为占位符。

> 快速版（deb/systemd/一键脚本）见 [../deployment.md](../deployment.md)。用户操作说明见 [user-guide.md](user-guide.md)。指标与告警见 [../operations.md](../operations.md)，备份恢复原理见 [../backup-restore.md](../backup-restore.md)。

## 1. 架构与端口规划

### 1.1 逻辑架构

```mermaid
flowchart LR
    C[客户端<br/>Flutter Android/Windows/Linux] -->|HTTPS / WSS<br/>443| R[OpenResty / Nginx]
    C -->|HTTPS 预签名 PUT / 下载| S3[OpenResty S3 vhost<br/>S3 API]
    R -->|127.0.0.1:25597| S[uchat-server 容器]
    A[管理员浏览器<br/>SSH 隧道] -->|127.0.0.1:25600| AD[uchat-admin 容器]
    AD -->|容器内网 25598| S
    S -->|5432 内部网络| PG[(PostgreSQL)]
    S -->|6379 内部网络| RD[(Redis)]
    S -->|S3 API HTTPS| RS[(RustFS / MinIO / S3)]
    S3 -->|127.0.0.1:52012| RS
```

角色说明：

| 组件 | 进程/容器 | 默认端口 | 暴露范围 | 说明 |
|------|-----------|----------|----------|------|
| 公网 API | `uchat-server` | `25597` | 仅绑定 `127.0.0.1`，由 OpenResty 反代 | REST + WebSocket，媒体上传/下载路径 `/files/*` |
| 内部管理 API | `uchat-server` | `25598` | 仅 Docker 内网 | `/metrics`、`/manager/**`，绝不发布到公网 |
| 管理面板 | `uchat-admin` | `25600` | 仅绑定 `127.0.0.1` | 静态面板 + 同源代理 `25598`，推荐 SSH 隧道访问 |
| PostgreSQL | 独立或复用容器 | `5432` | 仅内网 | 自动迁移 `_uchat_migrations` |
| Redis | 独立或复用容器 | `6379` | 仅内网 | sessions / events / cache 使用独立 DB 序号 |
| 对象存储 | RustFS / MinIO / S3 | S3 API 端口 | 经独立 HTTPS 域名暴露 | bucket 公共读对象，写入走预签名 PUT |

### 1.2 端口与防火墙

- 公网只允许 `80/tcp`（ACME 验证 + 跳转 HTTPS）和 `443/tcp`（HTTPS/WSS）。
- 禁止把 PostgreSQL `5432`、Redis `6379`、内部管理 `25598` 暴露到公网；宿主机已有数据库时只允许容器网络访问。
- 新部署时 `25597/25600` 只发布到 `127.0.0.1`；不要绑定 `0.0.0.0`。
- 如使用云服务器安全组，入站只放行 22/12222（SSH）、80、443（按需），不要放行数据库/Redis/内部管理端口。
- 出站需能访问对象存储/S3 endpoint；若使用极光推送需能访问 `https://api.jpush.cn`。

## 2. 部署前检查清单

在目标主机执行：

```bash
# 系统与资源
uname -m                      # x86_64
cat /etc/os-release
nproc; free -h; df -h /
docker version --format '{{.Server.Version}}'
docker compose version
# 现有端口/容器（确认 25597/25600/25598 未被占用，5432/6379 是否为已有服务）
ss -ltnp | grep -E ':(80|443|25597|25598|25600|5432|6379|9000|52012)\b' || true
docker ps --format 'table {{.Names}}\t{{.Image}}\t{{.Ports}}'
# 现有 Docker 网络（复用已有 PostgreSQL/Redis 时确认网络名和连通性）
docker network ls
```

必须提前准备：

- [ ] 两个域名解析完成：`chat.example.com`（Uchat API/WSS/媒体）与 `s3.example.com`（对象存储 S3 API）；A/AAAA 指向服务器公网 IP。
- [ ] HTTPS 证书签发方式确定（推荐 1Panel DNS 验证或 certbot HTTP-01）。
- [ ] 数据库名、专用账号、密码；若复用已有数据库，先确认旧数据保留/清空策略。
- [ ] Redis 密码与 DB 序号（sessions/events/cache 建议 0/1/2 或独立实例）。
- [ ] 对象存储 endpoint、access key、secret key、bucket 名称，以及 bucket 公共读对象策略。
- [ ] 已决定媒体存储用 S3/RustFS（支持预签名直传）还是本地磁盘（`[local].enabled=true`，自动回退 multipart）。
- [ ] 至少保留一份当前数据库/对象存储备份或确认允许清空旧数据。
- [ ] 若资源紧张（2C/2G 及以下），给容器设置内存上限并保留 Swap；不要在目标机从源码编译 Rust，优先使用 GHCR 预构建镜像。

## 3. 准备 PostgreSQL

### 3.1 创建数据库与专用角色（全新部署）

使用超级用户连接 PostgreSQL（示例为已有容器 `pg-uchat`；名称按实际替换）：

```bash
docker exec -it pg-uchat psql -U postgres -d postgres
```

```sql
CREATE ROLE uchat LOGIN PASSWORD 'REPLACE_WITH_STRONG_PASSWORD' NOSUPERUSER NOCREATEDB NOCREATEROLE;
CREATE DATABASE uchat OWNER uchat;
\c uchat
SET ROLE uchat;
CREATE EXTENSION IF NOT EXISTS pg_trgm;
RESET ROLE;
-- 确认扩展归属
SELECT extname, pg_get_userbyid(extowner) FROM pg_extension WHERE extname = 'pg_trgm';
```

说明：

- Uchat v1.0.5 需要 `pg_trgm` 扩展（迁移 v10 创建 GIN 三元组索引）。如果数据库账号无权限执行 `CREATE EXTENSION`，请由超级用户预先创建并确保扩展归属 `uchat` 或具备使用权限。
- 角色 `uchat` 不需要超级用户权限；不要用 `postgres`/超级用户作为应用连接账号。
- 应用启动时会自动执行迁移 v1..v12，并写入 `_uchat_migrations`；可通过以下命令确认：

```bash
docker exec -it pg-uchat psql -U uchat -d uchat -c \
  "SELECT version, name, applied_at FROM _uchat_migrations ORDER BY version;"
```

### 3.2 复用已有数据库（保留数据升级）

1. 先备份（必须）：`pg_dump -Fc` 生成自定义格式备份。
2. 确认应用角色能连接，且密码与 URL 中一致；URL 中特殊字符需 percent-encode。
3. 启动新版本服务端，观察日志出现 `应用数据库迁移 N-...` 直到最新版本。
4. 验证 `_uchat_migrations` 版本连续、`/readyz` 返回成功、旧用户/消息可读取。

### 3.3 清空重建（确认丢弃旧数据时）

```sql
SELECT pg_terminate_backend(pid) FROM pg_stat_activity WHERE datname = 'uchat' AND pid <> pg_backend_pid();
DROP DATABASE IF EXISTS uchat;
CREATE DATABASE uchat OWNER uchat;
```

然后重新创建扩展（见 §3.1）。**此操作不可恢复，执行前必须确认。**

### 3.4 连接串格式

```toml
[database]
type = "postgres"
url = "postgresql://uchat:<URL_ENCODED_PASSWORD>@<pg-host>:5432/uchat"
```

- `<pg-host>`：独立 Compose 网络内用服务名；复用已有 Docker 网络时用 PostgreSQL 容器名或服务别名（需在同一 Docker 网络）。
- 不要把数据库端口发布到公网；应用容器与数据库容器必须在同一内部网络，或通过受控内网访问。

## 4. 准备 Redis

- 建议复用已有 Redis 或单独启动 `redis:7-alpine`，开启 AOF/持久化可选（会话丢失只影响登录态，不影响消息数据）。
- 若 Redis 开启 `requirepass`，URL 格式：

```toml
[redis.sessions]
url = "redis://:<URL_ENCODED_PASSWORD>@<redis-host>:6379/0"
[redis.events]
url = "redis://:<URL_ENCODED_PASSWORD>@<redis-host>:6379/1"
[redis.cache]
url = "redis://:<URL_ENCODED_PASSWORD>@<redis-host>:6379/2"
```

检查连通性与隔离：

```bash
docker exec -it redis-uchat redis-cli -a 'REDIS_PASSWORD' --no-auth-warning PING
docker exec -it redis-uchat redis-cli -a 'REDIS_PASSWORD' --no-auth-warning INFO keyspace
```

- 三个 DB 序号应独立，避免与其他应用冲突；旧 Uchat 数据清理时只清空对应 DB（确认里面只有旧 `user_sessions:*` 等 Uchat key）。
- 不要将 6379 暴露公网；如需多实例，确保所有实例共享同一个 Redis 用于 events/sessions/cache。

## 5. 准备对象存储（RustFS / MinIO / S3）

### 5.1 创建 bucket 与访问密钥

1. 创建专用 bucket：`uchat`（名称需与 `[minio].bucket` 一致）。
2. 创建专用 Access Key / Secret Key（不要直接复用管理员 root key，若平台限制则仅在受控环境使用并轮换）。
3. 权限至少包含：`s3:PutObject`、`s3:GetObject`、`s3:HeadObject`、`s3:DeleteObject`、`s3:ListBucket`（服务端清理孤儿对象/检查对象存在需要）。
4. 给 bucket 配置匿名只读策略（仅 `s3:GetObject`，不要开放 `ListBucket`）：

```json
{
  "Version": "2012-10-17",
  "Statement": [
    {
      "Sid": "PublicReadGetObject",
      "Effect": "Allow",
      "Principal": { "AWS": ["*"] },
      "Action": ["s3:GetObject"],
      "Resource": ["arn:aws:s3:::uchat/*"]
    }
  ]
}
```

验证：

```bash
# 匿名访问不存在对象应为 404（若为 403 说明公共读策略未生效）
curl -sI https://s3.example.com/uchat/nonexistent
# 匿名 ListBucket 应被拒绝（403）
curl -sI 'https://s3.example.com/uchat/?list-type=2'
```

### 5.2 S3 Endpoint 与路径风格

- 服务端 `[minio].endpoint` 必须是**客户端可访问的 HTTPS S3 API 地址**（例如 `https://s3.example.com`），因为客户端拿到的预签名 PUT URL 由该 endpoint 生成。
- `[minio].base_url` 用于生成媒体下载 URL（`<base_url>/<bucket>/<object>`），一般与 endpoint 相同，例如 `https://s3.example.com`。
- 服务端 SDK 使用 path-style（已固定），反向代理必须保留原始路径和 `Host` 头，不要把 bucket 前缀改写掉。
- 如果服务端容器访问公网域名的 443 回环不通，可在 Compose 中为服务端增加：

```yaml
extra_hosts:
  - "s3.example.com:172.18.0.1"   # 改为实际 Docker bridge gateway
```

并用 `curl -vk https://s3.example.com/...` 在容器内验证证书和连通性。

### 5.3 本地磁盘存储（不使用 S3 时）

```toml
[local]
enabled = true
storage_dir = "/var/lib/uchat/data"

[minio]
endpoint = "https://chat.example.com"   # 仍需保留此段配置，base_url 用于 `/files` 下载
access_key = "unused"
secret_key = "unused"
bucket = "uchat"
base_url = "https://chat.example.com"
```

- 本地存储下预签名直传接口返回 `direct=false`，客户端自动回退分块 multipart 上传。
- 必须持久化 `/var/lib/uchat/data` 卷并纳入备份。

## 6. 反向代理、HTTPS 与证书

### 6.1 DNS

| 域名 | 记录 | 用途 |
|------|------|------|
| `chat.example.com` | A -> 服务器 IPv4，AAAA -> 服务器 IPv6（如有） | REST/WS/媒体访问 |
| `s3.example.com` | A/AAAA 同上 | RustFS/S3 API 与预签名上传/下载 |

验证：

```bash
getent ahosts chat.example.com
getent ahosts s3.example.com
```

### 6.2 使用 1Panel 申请证书（DNS 验证）

1. 在 1Panel 面板的“证书”中选择 Let's Encrypt / 其他 ACME，验证方式选 DNS（推荐 Cloudflare / 阿里云 / 腾讯云 DNS 账号，或手动 DNS）。
2. 为 `chat.example.com` 与 `s3.example.com` 各申请一张证书（或 SAN 合并），等待状态变为 `ready`。
3. 若通过 1Panel 站点管理创建站点并绑定证书，1Panel 会把证书写入站点 `ssl/` 目录并管理续期；若采用本文的手写 OpenResty 站点配置，可从 1Panel 证书记录导出 `pem`/`private_key` 到站点目录，并配置同步任务（见 §6.5）。

### 6.3 OpenResty vhost（Uchat）

放入 `/opt/1panel/apps/openresty/openresty/conf/conf.d/chat.example.com.conf`（等价 Nginx 配置也可）：

```nginx
server {
    listen 80;
    listen [::]:80;
    server_name chat.example.com;
    access_log /www/sites/chat.example.com/log/access.log main;
    error_log  /www/sites/chat.example.com/log/error.log;

    location ^~ /.well-known/acme-challenge {
        allow all;
        root /usr/share/nginx/html;
    }
    location / { return 301 https://$host$request_uri; }
}

server {
    listen 443 ssl http2;
    listen [::]:443 ssl http2;
    server_name chat.example.com;
    access_log /www/sites/chat.example.com/log/access.log main;
    error_log  /www/sites/chat.example.com/log/error.log;

    ssl_certificate     /www/sites/chat.example.com/ssl/fullchain.pem;
    ssl_certificate_key /www/sites/chat.example.com/ssl/privkey.pem;
    ssl_protocols TLSv1.2 TLSv1.3;
    ssl_prefer_server_ciphers off;
    ssl_session_cache shared:SSL:10m;
    ssl_session_timeout 10m;
    add_header Strict-Transport-Security "max-age=31536000" always;

    client_max_body_size 64m;   # 服务端媒体上限 25MiB，留足 multipart 开销

    location / {
        proxy_pass http://127.0.0.1:25597;
        proxy_http_version 1.1;
        proxy_set_header Host $host;
        proxy_set_header X-Real-IP $remote_addr;
        proxy_set_header X-Forwarded-For $proxy_add_x_forwarded_for;
        proxy_set_header X-Forwarded-Proto $scheme;
        proxy_set_header Upgrade $http_upgrade;
        proxy_set_header Connection $http_connection;
        proxy_read_timeout 3600s;
        proxy_send_timeout 3600s;
        proxy_request_buffering off;
        proxy_buffering off;
    }
}
```

要点：

- `/auth/ws` WebSocket 必须转发 `Upgrade`/`Connection`，`proxy_read_timeout` 必须足够大（默认 3600s）。
- 上传最大 25 MiB；`client_max_body_size` 设 64m 可同时覆盖 multipart 边界与预签名 PUT 代理。
- `X-Forwarded-Proto https` + 服务端 `cookie_secure=true`，否则登录 Cookie 不带 Secure 或反代下鉴权异常。

### 6.4 OpenResty vhost（S3 / RustFS API）

```nginx
server {
    listen 80;
    listen [::]:80;
    server_name s3.example.com;
    access_log /www/sites/s3.example.com/log/access.log main;
    error_log  /www/sites/s3.example.com/log/error.log;
    location ^~ /.well-known/acme-challenge { allow all; root /usr/share/nginx/html; }
    location / { return 301 https://$host$request_uri; }
}

server {
    listen 443 ssl http2;
    listen [::]:443 ssl http2;
    server_name s3.example.com;
    access_log /www/sites/s3.example.com/log/access.log main;
    error_log  /www/sites/s3.example.com/log/error.log;

    ssl_certificate     /www/sites/s3.example.com/ssl/fullchain.pem;
    ssl_certificate_key /www/sites/s3.example.com/ssl/privkey.pem;
    ssl_protocols TLSv1.2 TLSv1.3;
    ssl_prefer_server_ciphers off;
    ssl_session_cache shared:SSL:10m;
    ssl_session_timeout 10m;
    add_header Strict-Transport-Security "max-age=31536000" always;

    client_max_body_size 64m;
    location / {
        proxy_pass http://127.0.0.1:52012;   # 改为 RustFS S3 API 实际端口
        proxy_http_version 1.1;
        proxy_set_header Host $host;         # 必须保留原 Host，SigV4 签名包含 Host
        proxy_set_header X-Real-IP $remote_addr;
        proxy_set_header X-Forwarded-For $proxy_add_x_forwarded_for;
        proxy_set_header X-Forwarded-Proto $scheme;
        proxy_request_buffering off;
        proxy_buffering off;
        proxy_read_timeout 300s;
        proxy_send_timeout 300s;
    }
}
```

修改配置后先测试再 reload：

```bash
docker exec -it openresty-container openresty -t
docker exec -it openresty-container openresty -s reload
```

### 6.5 证书续期同步（手写 vhost 时）

若站点配置不是由 1Panel 生成，1Panel 续期后只更新其数据库记录时，需要一个同步脚本把最新 `pem/private_key` 写入 OpenResty 站点 `ssl/` 并 reload。示例 `/opt/uchat/sync-certs.sh`（按 1Panel SQLite 库路径调整）：

```bash
#!/bin/bash
set -euo pipefail
changed=$(python3 - <<'PY'
import sqlite3, pathlib, os
con = sqlite3.connect('file:/opt/1panel/db/1Panel.db?mode=ro', uri=True)
root = pathlib.Path('/opt/1panel/apps/openresty/openresty/www/sites')
domains = ('chat.example.com', 's3.example.com')
changed = False
for domain in domains:
    row = con.execute(
        "SELECT pem, private_key FROM website_ssls WHERE primary_domain=? AND status='ready' ORDER BY id DESC LIMIT 1",
        (domain,),
    ).fetchone()
    if not row or not row[0] or not row[1]:
        continue
    for name, data, mode in (('fullchain.pem', row[0], 0o644), ('privkey.pem', row[1], 0o600)):
        p = root / domain / 'ssl' / name
        p.parent.mkdir(parents=True, exist_ok=True)
        content = data if data.endswith('\n') else data + '\n'
        if not p.exists() or p.read_text() != content:
            p.write_text(content)
            os.chmod(p, mode)
            changed = True
print('changed' if changed else 'unchanged')
PY
)
if [ "$changed" = "changed" ]; then
  docker exec openresty-container openresty -s reload >/dev/null 2>&1 || true
fi
```

加入 cron：

```cron
17 4 * * * root /opt/uchat/sync-certs.sh >> /opt/uchat/logs/certs.log 2>&1
```

> 更简单的做法是在 1Panel 中为两个域名创建反代站点并绑定证书，由 1Panel 负责推送和续期；手工配置时务必保留同步任务。

## 7. 部署 Uchat 服务（Docker Compose）

### 7.1 获取镜像

推荐使用 Release/CI 发布的 GHCR 镜像：

```bash
docker pull ghcr.io/dingwh03/uchat-server:1.0.5
```

- 如果包为私有，需要先 `docker login ghcr.io -u <github-user>`（使用具备 `read:packages` 的 token）。
- 国内网络拉取慢时可在 Docker daemon 配置代理（systemd drop-in 设置 `HTTP_PROXY/HTTPS_PROXY`），或本地 `docker save` 后传输到目标机 `docker load`。
- 也可以从源码构建：`docker build -f docker/Dockerfile.app -t uchat:1.0.5 .`（多阶段构建，仅依赖 Docker 网络拉取基础镜像与 crates）。

### 7.2 目录与配置文件

```bash
sudo install -d -m 0750 /opt/uchat
sudo install -d -m 0750 /opt/uchat/logs/server /opt/uchat/logs/admin
sudo install -m 0600 /dev/null /opt/uchat/config.toml
sudo editor /opt/uchat/config.toml
```

`/opt/uchat/config.toml` 示例（所有敏感值替换为占位符，URL 特殊字符需编码）：

```toml
[database]
type = "postgres"
url = "postgresql://uchat:<DB_PASSWORD>@pg-uchat:5432/uchat"

[server]
address = "0.0.0.0:25597"        # 容器内监听；宿主机只映射 127.0.0.1:25597
cookie_secure = true            # HTTPS 反代下必须 true
session_expire_secs = 7200
min_client_version = "1.0.5"     # 低于此版本的客户端返回 HTTP/WS 426
upgrade_url = "https://github.com/DingWH03/uchat/releases/latest"

[admin]
enabled = true
address = "0.0.0.0:25598"        # 仅容器网络可访问，不发布到宿主机

[redis.sessions]
url = "redis://:<REDIS_PASSWORD>@redis-uchat:6379/0"
[redis.events]
url = "redis://:<REDIS_PASSWORD>@redis-uchat:6379/1"
[redis.cache]
url = "redis://:<REDIS_PASSWORD>@redis-uchat:6379/2"

[minio]
endpoint = "https://s3.example.com"
access_key = "<S3_ACCESS_KEY>"
secret_key = "<S3_SECRET_KEY>"
bucket = "uchat"
base_url = "https://s3.example.com"

[local]
enabled = false                 # 使用本地磁盘时改 true，并设置 storage_dir 挂载卷
storage_dir = "/var/lib/uchat/data"

[push]
enabled = false
provider = "webhook"
endpoint = ""
token = ""
timeout_secs = 5
jpush_app_key = ""
jpush_master_secret = ""
apns_production = false

[log]
level = "info"
dir = "/var/log/uchat"
console = true
max_file_bytes = 5242880
max_files = 5
max_age_days = 7
queue_capacity = 2048

[archive]
retention_days = 0              # >0 时启用每日消息归档，例如 30
```

配置说明：

- `[server].address` 在容器内必须是 `0.0.0.0:25597`；宿主机安全由 Compose 的 `127.0.0.1:25597:25597` 绑定保证。
- `[admin].address` 必须只在容器网络使用；`uchat-admin` 通过 `http://uchat-server:25598` 访问它。
- `redirect`/反向代理改变域名时检查 `[minio].base_url` 与媒体 URL。
- `[push]` 默认关闭；启用极光推送时同时配置 `JPUSH_APPKEY`（编译客户端）与 `jpush_app_key/jpush_master_secret`（服务端）。
- 日志轮转参数不要无限增大，低内存主机建议保持默认或更小保留量。
- 文件权限设为 `0600 root:root`，不要放进公共镜像或 Git。

### 7.3 `docker-compose.yml`

复用已有 Docker 网络（示例网络名 `1panel-network`，请按实际替换）连接已有 PostgreSQL/Redis 容器：

```yaml
services:
  uchat-server:
    image: ghcr.io/dingwh03/uchat-server:1.0.5
    container_name: uchat-server
    restart: unless-stopped
    command: ["uchat-server"]
    environment:
      CONFIG_PATH: /app/config.toml
      UCHAT_LOG_DIR: /var/log/uchat
      RUST_LOG: info
    volumes:
      - /opt/uchat/config.toml:/app/config.toml:ro
      - /opt/uchat/logs/server:/var/log/uchat
    extra_hosts:
      - "s3.example.com:172.18.0.1"   # 可选：容器访问宿主 OpenResty 回环；改为实际网关
    ports:
      - "127.0.0.1:25597:25597"       # 仅本机反代访问
    networks:
      - existing-net
    mem_limit: 256m
    healthcheck:
      test: ["CMD", "curl", "-fsS", "http://127.0.0.1:25597/healthz"]
      interval: 10s
      timeout: 3s
      retries: 10
      start_period: 10s

  uchat-admin:
    image: ghcr.io/dingwh03/uchat-server:1.0.5
    container_name: uchat-admin
    restart: unless-stopped
    command: ["uchat-admin"]
    environment:
      UCHAT_ADMIN_LISTEN: "0.0.0.0:25600"
      UCHAT_ADMIN_UPSTREAM: "http://uchat-server:25598"
      UCHAT_ADMIN_TRUSTED_PROXIES: "127.0.0.1/32,::1/128"
      UCHAT_LOG_DIR: /var/log/uchat
      RUST_LOG: info
    volumes:
      - /opt/uchat/logs/admin:/var/log/uchat
    ports:
      - "127.0.0.1:25600:25600"       # 仅本机；通过 SSH 隧道访问
    networks:
      - existing-net
    depends_on:
      uchat-server:
        condition: service_healthy
    mem_limit: 64m

networks:
  existing-net:
    external: true
    name: 1panel-network
```

说明：

- 如果独立新建 PostgreSQL/Redis，可把它们作为同一 Compose 内的服务，不要发布 5432/6379 到宿主机；服务名即为连接 host。
- `mem_limit` 防止 2G 主机 OOM；根据监控调整。
- `extra_hosts` 仅在容器无法直接访问公网域名 443 时需要；验证 `docker exec uchat-server curl -fsS https://s3.example.com/...`。
- 若复用已有网络且容器名会变化，建议为数据库/Redis 使用固定别名或通过 `network_connect` 连接；修改后重启服务端。
- GHCR 镜像内已包含 `curl`、`ca-certificates`，可用于健康检查与 HTTPS S3 请求。

### 7.4 启动与日志

```bash
cd /opt/uchat
sudo docker compose config >/dev/null
sudo docker compose up -d
sudo docker compose ps
sudo docker logs -f --tail 100 uchat-server
sudo docker logs -f --tail 50 uchat-admin
```

首次启动日志应看到：

- `应用数据库迁移 N-...` 直到当前最新迁移（v1.0.5 为 12）
- `[Session] Redis连接成功`、`[Cache] Redis连接成功`
- `MinIO连接成功` / `Bucket 'uchat' 已存在且策略正确`
- 监听 `0.0.0.0:25597`、管理 API `0.0.0.0:25598`
- `uchat-admin` 监听 `0.0.0.0:25600`

## 8. 启动与验收

### 8.1 基础健康检查

```bash
curl -fsS http://127.0.0.1:25597/healthz
curl -fsS http://127.0.0.1:25597/readyz
curl -fsS http://127.0.0.1:25600/healthz
curl -fsS https://chat.example.com/healthz
curl -fsS https://chat.example.com/readyz
```

预期 `{"status":true,"code":200,...,"version":"1.0.5"}`。`/readyz` 失败时按 §11 检查 DB/Redis/S3。

### 8.2 端口暴露检查

```bash
ss -ltnp | grep -E ':(25597|25598|25600)\b'
# 预期仅 127.0.0.1:25597 与 127.0.0.1:25600；25598 不应出现在宿主机监听
docker compose ps
# 宿主机防火墙/安全组只放行 80/443（以及 SSH）
```

### 8.2.1 版本兼容检查

```bash
# 公开版本元数据（不要求版本头）
curl -fsS https://chat.example.com/meta/version
# 缺少客户端版本头应返回 426
curl -sS -o /dev/null -w '%{http_code}\n' https://chat.example.com/auth/check_session
# 带合规版本头应返回 401（未登录）而不是 426
curl -sS -o /dev/null -w '%{http_code}\n' \
  -H 'X-Uchat-Client-Version: 1.0.5' \
  -H 'X-Uchat-Protocol-Version: 5' \
  https://chat.example.com/auth/check_session
```

版本策略与升级流程详见 [versioning.md](versioning.md)。

### 8.3 端到端功能验收

按顺序验证（测试完成后可清理测试用户/媒体或重建数据库）：

1. **注册/登录**：客户端填 `https://chat.example.com`，注册用户 A、B，登录成功；`/auth/check_session` 返回角色。
2. **WebSocket**：登录后客户端在线状态正常；可用 `curl`/`websocat` 或客户端验证 `/auth/ws` 升级成功（HTTP 101）。
3. **私聊/群聊**：发送文本、创建群、拉人、发送群消息；A/B 实时收到。
4. **媒体上传**：发送图片/文件；S3 模式下日志或响应显示 `direct=true`，预签名 PUT 成功，`commit` 返回媒体 URL，匿名访问媒体 URL 返回 200 且内容一致；本地存储模式回退 multipart 上传成功。
5. **消息互动**：表情回应实时更新、多选转发、收藏/置顶、会话内搜索与全局搜索、消息导出。
6. **群管理**：成员禁言/全员禁言（普通成员被拒绝、管理员/群主豁免）、群文件列表与删除、入群审批、公告。
7. **通知与设备**：通知设置/静默时段保存、会话静音、设备列表与下线其他设备。
8. **管理后台**：通过 SSH 隧道访问 `http://127.0.0.1:25600`，确认可查看管理功能；不要把面板暴露公网。
9. **证书**：`openssl s_client -connect chat.example.com:443 -servername chat.example.com` 检查签发者与到期时间；HTTP 80 访问应 301 跳 HTTPS。

### 8.4 数据库/Redis/S3 检查

```bash
# 数据库迁移与计数
docker exec -it pg-uchat psql -U uchat -d uchat -c \
  "SELECT string_agg(version::text, ',' ORDER BY version) FROM _uchat_migrations;"
docker exec -it pg-uchat psql -U uchat -d uchat -c \
  "SELECT (SELECT count(*) FROM users) users, (SELECT count(*) FROM messages) priv_msgs;"

# Redis
docker exec -it redis-uchat redis-cli -a 'REDIS_PASSWORD' --no-auth-warning INFO keyspace

# S3 桶策略（匿名 GET 对象应 200/404，匿名 list 应 403）
curl -sI https://s3.example.com/uchat/nonexistent
```

## 9. 备份、恢复与升级

### 9.1 备份（Docker 场景）

至少备份三类数据：

1. **PostgreSQL**：用 `pg_dump -Fc` 逻辑备份（推荐定时任务，保留 14 天+）：

```bash
docker exec -e PGPASSWORD='DB_PASSWORD' pg-uchat \
  pg_dump -U uchat -d uchat -Fc > /var/backups/uchat/uchat-$(date -u +%Y%m%dT%H%M%SZ).dump
```

2. **对象存储**：使用 RustFS/MinIO 版本控制、快照或 `mc mirror`/S3 同步到备份桶；确认媒体对象与缩略图一并备份。
3. **配置**：`/opt/uchat/config.toml` 含数据库/Redis/S3 凭据，单独加密保存（如 GPG/密码管理器），不要放入普通备份明文目录或 Git。

本地磁盘模式还需归档 `/var/lib/uchat/data`。详细脚本模式见 [../backup-restore.md](../backup-restore.md)。

### 9.2 恢复

1. 停止 `uchat-server`（`docker compose stop uchat-server`）。
2. 重建空数据库/角色并恢复 dump：`pg_restore --clean --if-exists -U uchat -d uchat backup.dump`。
3. 恢复对象存储或本地存储目录。
4. 启动 `uchat-server`，执行 `/readyz`、登录与媒体访问验证。
5. 定期（建议每季度）在独立空环境做恢复演练。

### 9.3 版本升级

```bash
# 1) 先备份数据库与对象存储
# 2) 拉取新镜像（或更新 compose 中 image tag），并记录旧版本
sudo docker compose pull
sudo docker compose up -d
sudo docker logs -f --tail 100 uchat-server   # 观察迁移完成
curl -fsS https://chat.example.com/readyz
```

- 数据库迁移通常向前兼容并自动执行；涉及破坏性变更前请阅读对应版本 CHANGELOG 与迁移脚本。
- 回滚镜像不自动回滚数据库；如需回滚数据库必须使用升级前备份恢复。
- 客户端与服务端协议版本要匹配：当前协议 v5；旧协议帧会收到 426 升级提示。尽量先升级服务端并同步更新客户端。
- 可用 `tools/upgrade_drill.sh` 在本地 Docker PostgreSQL 演练旧版本数据库升级。

## 10. 监控与告警

- 内部管理口 `127.0.0.1:25598/metrics` 提供 Prometheus 指标（HTTP/WS/消息/推送/媒体/归档/死信）。采集端应通过容器内网或 SSH 隧道访问，不要暴露公网。
- 推荐告警：
  - `/readyz` 非 200 持续 1 分钟；
  - 5xx 比例 > 5%、P99 > 1s；
  - 推送积压 > 100 持续 10 分钟、`uchat_push_dead_letter_total` 增加；
  - 磁盘使用率 > 80%（日志、PostgreSQL、RustFS 数据、媒体备份增长）；
  - 容器重启次数增长、内存接近上限/OOM。
- `deploy/monitoring/` 提供 Prometheus + Grafana 最小配置；生产建议监控栈只监听内网/VPN。
- 日志：`/opt/uchat/logs/{server,admin}`；确认轮转参数与磁盘容量匹配。

## 11. 排障手册

| 现象 | 排查顺序 | 处理 |
|------|----------|------|
| 公网 `502 Bad Gateway` | OpenResty 配置/容器端口 | `docker ps` 看 uchat-server 是否 healthy；`ss -ltnp \| grep 25597`；OpenResty 错误日志；确认 `proxy_pass http://127.0.0.1:25597` |
| 登录 401/Cookie 不生效 | HTTPS/Cookie 属性/反代头 | `[server].cookie_secure` 与访问协议一致（HTTPS=true）；反代传 `Host`、`X-Forwarded-Proto https`；清除旧 Cookie 重试 |
| WebSocket 连接失败/断线 | Upgrade 头/超时 | 检查 `proxy_http_version 1.1`、`Upgrade`/`Connection` 头与 `proxy_read_timeout`；公网 443 是否放行 |
| 客户端 426 协议错误 | 客户端/服务端版本不匹配 | 升级客户端到支持协议 v5 的版本（或服务端协议版本与客户端一致） |
| 启动失败：pg_trgm/迁移权限 | 扩展/角色权限 | 超级用户预创建 `pg_trgm` 并确认数据库 owner/角色权限；查看服务端日志与 `_uchat_migrations` |
| 媒体上传 403/预签名失败 | S3 endpoint/凭据/策略/时钟 | 容器内 `curl -I https://s3.example.com/uchat/...`；检查 endpoint DNS/证书、`extra_hosts`、access/secret、bucket 策略；确认容器时间同步 |
| 媒体下载 403 | bucket 匿名读策略 | 配置 `s3:GetObject` allow `Principal:*`；验证公共 URL 200；不要开放 ListBucket |
| 媒体上传 413 | 反代 body 限制 | 提高 vhost `client_max_body_size`（建议 64m）；检查 OpenResty 全局限制 |
| `/readyz` 失败 | DB/Redis/S3 | 容器内执行连通性检查；核对密码、URL 编码、网络名与容器名；日志找具体错误 |
| 通知/推送不工作 | push 配置/权限 | 服务端 `[push].enabled`、provider、token/极光密钥；客户端推送 token 注册；用户通知开关与静默时段；死信表 |
| 内存不足/OOM | 资源限制/主机内存 | `docker stats`、`free -h`、`dmesg`；限制容器内存、增加 Swap/升级内存、减少日志/归档批量 |
| 证书续期后仍显示旧证书 | 同步任务 | 检查 1Panel 证书是否更新；执行 `/opt/uchat/sync-certs.sh`；`openssl s_client` 验证 |
| 1Panel 面板/证书申请失败 | DNS 账号/解析 | 确认域名 A/AAAA 已生效、DNS API 账号权限；查看 1Panel 操作日志与证书错误信息 |

日志与诊断分发：

```bash
sudo docker logs --tail 200 uchat-server
sudo docker logs --tail 100 uchat-admin
sudo tail -n 200 /opt/uchat/logs/server/*.log 2>/dev/null
sudo docker inspect --format '{{json .State}}' uchat-server
```

## 12. 安全基线

- [ ] `config.toml` 权限 `0600 root:root`；仓库/镜像/日志中不出现真实密码。
- [ ] 公网仅 80/443；25597/25600 只绑定 `127.0.0.1`；25598/5432/6379 不发布公网。
- [ ] HTTPS 启用 TLS1.2/1.3、HSTS；`cookie_secure=true`；管理面板仅 SSH 隧道/VPN 访问。
- [ ] 数据库应用角色非超级用户；Redis 有强密码；S3 使用专用 key，仅 `GetObject` 匿名读。
- [ ] 定期更新基础镜像/服务端镜像（关注安全修复与 Release Notes），升级前备份。
- [ ] 审计日志 `audit_logs`（登录/注销/下线/禁言/群文件删除）定期检查；管理员账号数量最小化。
- [ ] 客户端仅从官方 Release 下载并校验 `SHA256SUMS`/GPG；Windows 发布启用 Authenticode 签名。

## 13. 附录：首次部署命令速查

```bash
# 1. DNS 与证书（1Panel/ACME，DNS 验证）
# 2. PostgreSQL
docker exec -it pg-uchat psql -U postgres -d postgres -c \
  "CREATE ROLE uchat LOGIN PASSWORD 'STRONG_PASSWORD' NOSUPERUSER NOCREATEDB NOCREATEROLE;"
docker exec -it pg-uchat psql -U postgres -d postgres -c "CREATE DATABASE uchat OWNER uchat;"
docker exec -it pg-uchat psql -U postgres -d uchat -c \
  "SET ROLE uchat; CREATE EXTENSION IF NOT EXISTS pg_trgm; RESET ROLE;"
# 3. Redis / RustFS bucket 与策略按 §4/§5
# 4. OpenResty vhost + reload
docker exec -it openresty-container openresty -t && docker exec -it openresty-container openresty -s reload
# 5. 启动 Uchat
sudo docker compose -f /opt/uchat/docker-compose.yml up -d
# 6. 验收
curl -fsS https://chat.example.com/healthz
curl -fsS https://chat.example.com/readyz
sudo docker logs --tail 100 uchat-server
# 7. 备份 cron + 监控 + 证书同步 cron 按 §6/§9/§10 配置
```

完成以上步骤并逐项通过 §8 验收后，服务可用于生产。更多用户侧使用说明见 [user-guide.md](user-guide.md)。
