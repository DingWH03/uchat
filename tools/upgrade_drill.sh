#!/usr/bin/env bash
# PostgreSQL 升级演练：模拟 v1.0.2 数据库（迁移 v1~v6 + 旧数据），启动当前 server 应用新迁移并校验。
# 用法:
#   cargo build -p uchat-server --no-default-features --features postgres
#   ./tools/upgrade_drill.sh
# 可选环境变量: UCHAT_SERVER_BIN（默认 target/debug/uchat-server）, UCHAT_DRILL_PORT（默认自动选择）
set -euo pipefail

ROOT="$(cd "$(dirname "$0")/.." && pwd)"
SERVER_BIN="${UCHAT_SERVER_BIN:-$ROOT/target/debug/uchat-server}"
MIGRATIONS="$ROOT/bin/server/migrations/postgres"
IMAGE="${UCHAT_DRILL_PG_IMAGE:-postgres:16-alpine}"
if [[ -n "${UCHAT_DRILL_PORT:-}" ]]; then
  PORT="$UCHAT_DRILL_PORT"
else
  PORT="$(python3 - <<'PY'
import socket
for _ in range(200):
    s = socket.socket()
    s.bind(("127.0.0.1", 0))
    port = s.getsockname()[1]
    s.close()
    if port > 60000:
        continue
    ok = True
    for candidate in (port, port + 1000, port + 2000):
        probe = socket.socket()
        try:
            probe.bind(("127.0.0.1", candidate))
        except OSError:
            ok = False
        finally:
            probe.close()
    if ok:
        print(port)
        break
PY
)"
fi
API_PORT="$((PORT + 2000))"
ADMIN_PORT="$((PORT + 1000))"
CONTAINER="uchat-upgrade-drill-$$"
TMPDIR="$(mktemp -d /tmp/uchat-upgrade-drill.XXXXXX)"
SERVER_PID=""

cleanup() {
  local rc=$?
  if [[ $rc -ne 0 ]]; then
    echo "error: upgrade drill failed (exit=$rc, line=${FAIL_LINE:-?})" >&2
    if docker inspect "$CONTAINER" >/dev/null 2>&1; then
      echo "--- postgres container status ---" >&2
      docker ps -a --filter "name=$CONTAINER" >&2 || true
      docker logs --tail=50 "$CONTAINER" >&2 || true
    fi
  fi
  if [[ -n "$SERVER_PID" ]] && kill -0 "$SERVER_PID" 2>/dev/null; then
    kill "$SERVER_PID" 2>/dev/null || true
    wait "$SERVER_PID" 2>/dev/null || true
  fi
  docker rm -f "$CONTAINER" >/dev/null 2>&1 || true
  rm -rf "$TMPDIR"
  return $rc
}
trap 'FAIL_LINE=$LINENO; cleanup' EXIT

if [[ ! -x "$SERVER_BIN" ]]; then
  echo "error: server binary not found: $SERVER_BIN" >&2
  echo "build with: cargo build -p uchat-server --no-default-features --features postgres" >&2
  exit 1
fi
for f in "$MIGRATIONS"/000{1,2,3,4,5,6}_*.sql; do
  [[ -f "$f" ]] || { echo "error: migration missing: $f" >&2; exit 1; }
done

echo "[1/5] starting temporary PostgreSQL container on port $PORT"
docker run -d --name "$CONTAINER" \
  -e POSTGRES_USER=uchat -e POSTGRES_PASSWORD=drill_password -e POSTGRES_DB=uchat \
  -p "127.0.0.1:$PORT:5432" "$IMAGE" >/dev/null
READY=0
for _ in $(seq 1 90); do
  if docker exec "$CONTAINER" psql -U uchat -d uchat -c 'SELECT 1' >/dev/null 2>&1; then
    READY=1
    break
  fi
  sleep 1
done
if [[ "$READY" != "1" ]]; then
  echo "error: PostgreSQL container did not become ready" >&2
  docker logs --tail=50 "$CONTAINER" >&2 || true
  exit 1
fi

psql_exec() {
  docker exec -i "$CONTAINER" psql -U uchat -d uchat -v ON_ERROR_STOP=1 "$@"
}

echo "[2/5] applying v1.0.2 migrations v1~v6 and seeding legacy data"
psql_exec -q <<'SQL'
CREATE TABLE IF NOT EXISTS _uchat_migrations (
    version INTEGER PRIMARY KEY,
    name TEXT NOT NULL,
    applied_at TIMESTAMP NOT NULL DEFAULT CURRENT_TIMESTAMP
);
SQL
for spec in \
  "1 base 0001_base.sql" \
  "2 social_media 0002_social_media.sql" \
  "3 contact_timestamp_ms 0003_contact_timestamp_ms.sql" \
  "4 message_changes 0004_message_changes.sql" \
  "5 push 0005_push.sql" \
  "6 push_provider 0006_push_provider.sql"; do
  set -- $spec
  version="$1"; name="$2"; file="$3"
  psql_exec -q < "$MIGRATIONS/$file"
  psql_exec -q -c "INSERT INTO _uchat_migrations (version, name) VALUES ($version, '$name');"
done

psql_exec -q <<'SQL'
INSERT INTO users (id, username, password_hash, role) VALUES
  (1, 'legacy_alice', '$2b$12$legacyhashlegacyhashlegacyhashlegacyhashlegacyhashlegacyha', 'user'),
  (2, 'legacy_bob',   '$2b$12$legacyhashlegacyhashlegacyhashlegacyhashlegacyhashlegacyha', 'user');
SELECT setval(pg_get_serial_sequence('users', 'id'), 2, true);

INSERT INTO friendships (user_id, friend_id) VALUES (1, 2), (2, 1);
INSERT INTO ugroups (id, name, creator_id) VALUES (1, 'legacy_group', 1);
SELECT setval(pg_get_serial_sequence('ugroups', 'id'), 1, true);
INSERT INTO group_members (group_id, user_id, role) VALUES (1, 1, 'owner'), (1, 2, 'member');
INSERT INTO group_join_requests (group_id, user_id) VALUES (1, 2)
  ON CONFLICT DO NOTHING;

INSERT INTO messages (id, sender_id, receiver_id, message_type, message, timestamp, updated_at)
  VALUES (1, 1, 2, 'text', 'legacy private message', 1700000000000, 1700000000000);
INSERT INTO messages (id, sender_id, receiver_id, message_type, message, timestamp, updated_at)
  VALUES (2, 2, 1, 'image', 'http://legacy/media/legacy.png', 1700000001000, 1700000001000);
SELECT setval(pg_get_serial_sequence('messages', 'id'), 2, true);

INSERT INTO ugroup_messages (id, group_id, sender_id, message_type, message, timestamp, updated_at)
  VALUES (1, 1, 1, 'text', 'legacy group message', 1700000002000, 1700000002000);
SELECT setval(pg_get_serial_sequence('ugroup_messages', 'id'), 1, true);

INSERT INTO push_outbox (id, user_id, payload, attempts, next_attempt_at)
  VALUES (1, 1, '{"title":"legacy"}', 0, 1700000003000);
SELECT setval(pg_get_serial_sequence('push_outbox', 'id'), 1, true);
SQL

STORAGE_DIR="$TMPDIR/storage"
mkdir -p "$STORAGE_DIR"
cat > "$TMPDIR/config.toml" <<EOF
[database]
url = "postgresql://uchat:drill_password@127.0.0.1:$PORT/uchat"
type = "postgres"

[server]
address = "127.0.0.1:$API_PORT"
cookie_secure = false
session_expire_secs = 7200

[admin]
enabled = true
address = "127.0.0.1:$ADMIN_PORT"

[redis.sessions]
url = ""
[redis.events]
url = ""
[redis.cache]
url = ""

[minio]
endpoint = "http://127.0.0.1:9000"
access_key = "unused"
secret_key = "unused"
bucket = "uchat"
base_url = "http://127.0.0.1:9000"

[local]
enabled = true
storage_dir = "$STORAGE_DIR"

[push]
enabled = false

[log]
level = "info"
console = true
dir = "$TMPDIR/logs"
EOF

echo "[3/5] starting current server to apply new migrations"
CONFIG_PATH="$TMPDIR/config.toml" UCHAT_LOG_DIR="$TMPDIR/logs" "$SERVER_BIN" > "$TMPDIR/server.log" 2>&1 &
SERVER_PID=$!
READY=0
for _ in $(seq 1 60); do
  if curl -fsS "http://127.0.0.1:$API_PORT/healthz" >/dev/null 2>&1; then
    READY=1
    break
  fi
  if ! kill -0 "$SERVER_PID" 2>/dev/null; then
    echo "error: server exited during migration" >&2
    cat "$TMPDIR/server.log" >&2
    exit 1
  fi
  sleep 1
done
if [[ "$READY" != "1" ]]; then
  echo "error: server did not become healthy" >&2
  cat "$TMPDIR/server.log" >&2
  exit 1
fi
kill "$SERVER_PID" 2>/dev/null || true
wait "$SERVER_PID" 2>/dev/null || true
SERVER_PID=""

echo "[4/5] verifying migrated schema and legacy data"
VERIFY_OUTPUT="$(psql_exec -tA <<'SQL'
SELECT 'migrations=' || string_agg(version::text, ',' ORDER BY version) FROM _uchat_migrations;
SELECT 'users=' || count(*) FROM users;
SELECT 'private_messages=' || count(*) FROM messages;
SELECT 'group_messages=' || count(*) FROM ugroup_messages;
SELECT 'legacy_text=' || message FROM messages WHERE id = 1;
SELECT 'legacy_media=' || message FROM messages WHERE id = 2;
SELECT 'announcement=' || COALESCE(announcement, '<null>') FROM ugroups WHERE id = 1;
SELECT 'reply_null=' || COALESCE(reply_to_message_id::text, 'null') FROM messages WHERE id = 1;
SELECT 'mentions_empty=' || (mentions = '{}')::text FROM messages WHERE id = 1;
SELECT 'push_lock_null=' || COALESCE(locked_by, 'null') FROM push_outbox WHERE id = 1;
SELECT 'dead_letters_table=' || to_regclass('push_dead_letters')::text;
SELECT 'idx_sender_updated=' || to_regclass('idx_messages_sender_updated')::text;
SELECT 'idx_push_lease=' || to_regclass('idx_push_outbox_lease')::text;
SELECT 'reactions_table=' || to_regclass('message_reactions')::text;
SELECT 'favorites_table=' || to_regclass('message_favorites')::text;
SELECT 'pinned_table=' || to_regclass('pinned_messages')::text;
SELECT 'notif_table=' || to_regclass('user_notification_settings')::text;
SELECT 'mute_table=' || to_regclass('conversation_mutes')::text;
SELECT 'mute_all_false=' || (mute_all = FALSE)::text FROM ugroups WHERE id = 1;
SELECT 'member_mute_null=' || COALESCE(muted_until::text, 'null') FROM group_members WHERE group_id = 1 AND user_id = 2;
SELECT 'archive_private_table=' || to_regclass('messages_archive')::text;
SELECT 'archive_group_table=' || to_regclass('ugroup_messages_archive')::text;
SELECT 'trgm_ext=' || (EXISTS (SELECT 1 FROM pg_extension WHERE extname = 'pg_trgm'))::text;
SELECT 'audit_table=' || to_regclass('audit_logs')::text;
SELECT 'friend_request_history_table=' || to_regclass('friend_request_history')::text;
SQL
)"
echo "$VERIFY_OUTPUT"
for expected in \
  'migrations=1,2,3,4,5,6,7,8,9,10,11,12,13' \
  'users=2' \
  'private_messages=2' \
  'group_messages=1' \
  'legacy_text=legacy private message' \
  'legacy_media=http://legacy/media/legacy.png' \
  'announcement=' \
  'reply_null=null' \
  'mentions_empty=true' \
  'push_lock_null=null' \
  'dead_letters_table=push_dead_letters' \
  'idx_sender_updated=idx_messages_sender_updated' \
  'idx_push_lease=idx_push_outbox_lease' \
  'reactions_table=message_reactions' \
  'favorites_table=message_favorites' \
  'pinned_table=pinned_messages' \
  'notif_table=user_notification_settings' \
  'mute_table=conversation_mutes' \
  'mute_all_false=true' \
  'member_mute_null=null' \
  'archive_private_table=messages_archive' \
  'archive_group_table=ugroup_messages_archive' \
  'trgm_ext=true' \
  'audit_table=audit_logs' \
  'friend_request_history_table=friend_request_history'; do
  if ! grep -Fxq "$expected" <<< "$VERIFY_OUTPUT"; then
    echo "error: verification expected line missing: $expected" >&2
    exit 1
  fi
done

echo "[5/5] upgrade drill passed"
