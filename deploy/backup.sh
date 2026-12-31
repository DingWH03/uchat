#!/usr/bin/env bash
# Uchat PostgreSQL + 本地存储备份脚本。
# 用法:
#   UCHAT_CONFIG=/etc/uchat/config.toml UCHAT_BACKUP_DIR=/var/backups/uchat ./deploy/backup.sh
# 可选环境变量:
#   UCHAT_BACKUP_RETENTION_DAYS=14   备份保留天数（默认 14）
#   UCHAT_BACKUP_INCLUDE_CONFIG=1    额外备份 config.toml（权限 0600；默认不备份以避免泄露凭据）
#   PG_DUMP=pg_dump                  自定义 pg_dump 路径（远程 PostgreSQL 主机需安装 postgresql-client）
set -euo pipefail

if ! command -v python3 >/dev/null 2>&1; then
  echo "error: python3 is required" >&2
  exit 1
fi

CONFIG="${UCHAT_CONFIG:-/etc/uchat/config.toml}"
BACKUP_DIR="${UCHAT_BACKUP_DIR:-/var/backups/uchat}"
RETENTION_DAYS="${UCHAT_BACKUP_RETENTION_DAYS:-14}"
PG_DUMP_BIN="${PG_DUMP:-pg_dump}"

if [[ ! -f "$CONFIG" ]]; then
  echo "error: config not found: $CONFIG" >&2
  exit 1
fi
if ! command -v "$PG_DUMP_BIN" >/dev/null 2>&1; then
  echo "error: $PG_DUMP_BIN not found; install postgresql-client" >&2
  exit 1
fi
mkdir -p "$BACKUP_DIR"
chmod 700 "$BACKUP_DIR" 2>/dev/null || true

# 从 config.toml 读取连接信息；密码仅写入环境变量，不出现在命令行参数中。
eval "$(python3 - "$CONFIG" <<'PY'
import shlex, sys, tomllib
from urllib.parse import urlparse, unquote
try:
    with open(sys.argv[1], "rb") as f:
        cfg = tomllib.load(f)
except Exception as e:
    sys.exit(f"读取配置失败: {e}")
url = cfg.get("database", {}).get("url", "")
if not url.startswith(("postgresql://", "postgres://")):
    sys.exit("backup.sh 仅支持 PostgreSQL 数据库")
u = urlparse(url)
def q(v):
    return shlex.quote(str(v))
print(f"DB_HOST={q(u.hostname or 'localhost')}")
print(f"DB_PORT={q(u.port or 5432)}")
print(f"DB_USER={q(unquote(u.username or 'postgres'))}")
print(f"DB_NAME={q(unquote(u.path.lstrip('/')))}")
print(f"PGPASSWORD={q(unquote(u.password or ''))}")
print(f"export PGPASSWORD")
local_cfg = cfg.get("local", {})
print(f"STORAGE_ENABLED={q(1 if local_cfg.get('enabled') else 0)}")
print(f"STORAGE_DIR={q(local_cfg.get('storage_dir', './data'))}")
PY
)"

TS="$(date -u +%Y%m%dT%H%M%SZ)"
DB_DUMP="$BACKUP_DIR/db-$TS.dump"
STORAGE_ARCHIVE=""
CONFIG_COPY=""

echo "backing up PostgreSQL $DB_NAME@$DB_HOST:$DB_PORT -> $DB_DUMP"
"$PG_DUMP_BIN" \
  --host="$DB_HOST" --port="$DB_PORT" --username="$DB_USER" --dbname="$DB_NAME" \
  --format=custom --no-owner --no-privileges --file="$DB_DUMP"
chmod 600 "$DB_DUMP"

if [[ "$STORAGE_ENABLED" == "1" && -d "$STORAGE_DIR" ]]; then
  STORAGE_ARCHIVE="$BACKUP_DIR/storage-$TS.tar.gz"
  echo "backing up local storage $STORAGE_DIR -> $STORAGE_ARCHIVE"
  tar -C "$STORAGE_DIR" -czf "$STORAGE_ARCHIVE" .
  chmod 600 "$STORAGE_ARCHIVE"
fi

if [[ "${UCHAT_BACKUP_INCLUDE_CONFIG:-0}" == "1" ]]; then
  CONFIG_COPY="$BACKUP_DIR/config-$TS.toml"
  install -m 600 "$CONFIG" "$CONFIG_COPY"
fi

(
  cd "$BACKUP_DIR"
  files=("$(basename "$DB_DUMP")")
  [[ -n "$STORAGE_ARCHIVE" ]] && files+=("$(basename "$STORAGE_ARCHIVE")")
  [[ -n "$CONFIG_COPY" ]] && files+=("$(basename "$CONFIG_COPY")")
  sha256sum "${files[@]}" > "SHA256SUMS-$TS"
)

# 清理超过保留期的旧备份。
find "$BACKUP_DIR" -maxdepth 1 -type f \( \
  -name 'db-*.dump' -o -name 'storage-*.tar.gz' -o -name 'config-*.toml' -o -name 'SHA256SUMS-*' \
  \) -mtime +"$RETENTION_DAYS" -delete

echo "backup complete:"
echo "  db: $DB_DUMP"
[[ -n "$STORAGE_ARCHIVE" ]] && echo "  storage: $STORAGE_ARCHIVE"
[[ -n "$CONFIG_COPY" ]] && echo "  config: $CONFIG_COPY"
echo "  checksums: $BACKUP_DIR/SHA256SUMS-$TS"
