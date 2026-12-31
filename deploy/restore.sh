#!/usr/bin/env bash
# Uchat 恢复脚本（先停止 uchat-server，再执行恢复）。
# 用法:
#   UCHAT_CONFIG=/etc/uchat/config.toml ./deploy/restore.sh --yes [--db-only|--storage-only] <db.dump> [storage.tar.gz]
# 可选环境变量:
#   UCHAT_RESTORE_DB=<dbname>  恢复到指定数据库（默认使用配置中的数据库）
set -euo pipefail

usage() {
  cat <<'USAGE'
Usage: restore.sh --yes [--db-only|--storage-only] <db.dump> [storage.tar.gz]
  --yes           确认覆盖当前数据库/本地存储（必须显式提供）
  --db-only       仅恢复 PostgreSQL
  --storage-only  仅恢复本地存储
环境变量: UCHAT_CONFIG（默认 /etc/uchat/config.toml）, UCHAT_RESTORE_DB, PG_RESTORE
USAGE
}

ASSUME_YES=0
DB_ONLY=0
STORAGE_ONLY=0
ARGS=()
for arg in "$@"; do
  case "$arg" in
    --yes) ASSUME_YES=1 ;;
    --db-only) DB_ONLY=1 ;;
    --storage-only) STORAGE_ONLY=1 ;;
    -h|--help) usage; exit 0 ;;
    -*) echo "error: unknown option $arg" >&2; usage; exit 1 ;;
    *) ARGS+=("$arg") ;;
  esac
done
if [[ "$ASSUME_YES" != "1" ]]; then
  echo "error: must pass --yes to confirm restore (stop uchat-server first)" >&2
  usage
  exit 1
fi
if [[ "$DB_ONLY" == "1" && "$STORAGE_ONLY" == "1" ]]; then
  echo "error: --db-only and --storage-only cannot be combined" >&2
  exit 1
fi
if [[ ${#ARGS[@]} -lt 1 ]]; then
  usage
  exit 1
fi
DB_DUMP="${ARGS[0]}"
STORAGE_ARCHIVE="${ARGS[1]:-}"
CONFIG="${UCHAT_CONFIG:-/etc/uchat/config.toml}"
PG_RESTORE_BIN="${PG_RESTORE:-pg_restore}"

if [[ ! -f "$DB_DUMP" ]]; then
  echo "error: db dump not found: $DB_DUMP" >&2
  exit 1
fi
if [[ ! -f "$CONFIG" ]]; then
  echo "error: config not found: $CONFIG" >&2
  exit 1
fi
if ! command -v python3 >/dev/null 2>&1; then
  echo "error: python3 is required" >&2
  exit 1
fi

eval "$(python3 - "$CONFIG" "${UCHAT_RESTORE_DB:-}" <<'PY'
import shlex, sys, tomllib
from urllib.parse import urlparse, unquote
try:
    with open(sys.argv[1], "rb") as f:
        cfg = tomllib.load(f)
except Exception as e:
    sys.exit(f"读取配置失败: {e}")
url = cfg.get("database", {}).get("url", "")
if not url.startswith(("postgresql://", "postgres://")):
    sys.exit("restore.sh 仅支持 PostgreSQL 数据库")
u = urlparse(url)
db_override = sys.argv[2].strip()
db_name = db_override or unquote(u.path.lstrip("/"))
def q(v): return shlex.quote(str(v))
print(f"DB_HOST={q(u.hostname or 'localhost')}")
print(f"DB_PORT={q(u.port or 5432)}")
print(f"DB_USER={q(unquote(u.username or 'postgres'))}")
print(f"DB_NAME={q(db_name)}")
print(f"PGPASSWORD={q(unquote(u.password or ''))}")
print("export PGPASSWORD")
local_cfg = cfg.get("local", {})
print(f"STORAGE_DIR={q(local_cfg.get('storage_dir', './data'))}")
PY
)"

if [[ "$STORAGE_ONLY" != "1" ]]; then
  if ! command -v "$PG_RESTORE_BIN" >/dev/null 2>&1; then
    echo "error: $PG_RESTORE_BIN not found; install postgresql-client" >&2
    exit 1
  fi
  echo "restoring PostgreSQL -> $DB_NAME@$DB_HOST:$DB_PORT"
  "$PG_RESTORE_BIN" \
    --host="$DB_HOST" --port="$DB_PORT" --username="$DB_USER" --dbname="$DB_NAME" \
    --clean --if-exists --no-owner --no-privileges "$DB_DUMP"
fi

if [[ "$DB_ONLY" != "1" && -n "$STORAGE_ARCHIVE" ]]; then
  if [[ ! -f "$STORAGE_ARCHIVE" ]]; then
    echo "error: storage archive not found: $STORAGE_ARCHIVE" >&2
    exit 1
  fi
  echo "restoring local storage -> $STORAGE_DIR"
  # 拒绝包含绝对路径或父目录跳转的归档条目。
  if tar -tzf "$STORAGE_ARCHIVE" | grep -Eq '(^/|(^|/)\.\.(/|$))'; then
    echo "error: unsafe path in storage archive" >&2
    exit 1
  fi
  mkdir -p "$STORAGE_DIR"
  tar -xzf "$STORAGE_ARCHIVE" -C "$STORAGE_DIR"
fi

echo "restore complete; restart uchat-server and check /readyz"
