#!/usr/bin/env bash
# Build the Debian/Ubuntu package for uchat-server + uchat-admin.
#   ./packaging/server/build-deb.sh [amd64] [x64]
set -euo pipefail

ROOT="$(cd "$(dirname "$0")/../.." && pwd)"
ARCH="${1:-amd64}"
FLUTTER_ARCH="${2:-x64}"
VERSION="$(tr -d '[:space:]' < "$ROOT/VERSION")"
SERVER="$ROOT/target/release/uchat-server"
ADMIN="$ROOT/target/release/uchat-admin"
STAGE="$(mktemp -d)"
trap 'rm -rf "$STAGE"' EXIT

if [[ "${UCHAT_SKIP_BUILD:-0}" != "1" ]]; then
  (cd "$ROOT" && SQLX_OFFLINE=true cargo build --locked --release -p uchat-server \
    --no-default-features --features "${UCHAT_SERVER_FEATURES:-postgres,session-redis,cache-redis}")
  (cd "$ROOT" && SQLX_OFFLINE=true cargo build --locked --release -p uchat-admin)
fi
[[ -x "$SERVER" && -x "$ADMIN" ]] || {
  echo "error: release binaries missing at $SERVER / $ADMIN" >&2
  exit 1
}

mkdir -p "$STAGE/DEBIAN" "$STAGE/usr/bin" "$STAGE/lib/systemd/system" \
  "$STAGE/usr/share/uchat" "$STAGE/usr/share/doc/uchat-server"
install -m 0755 "$SERVER" "$STAGE/usr/bin/uchat-server"
install -m 0755 "$ADMIN" "$STAGE/usr/bin/uchat-admin"
install -m 0644 "$ROOT/packaging/server/uchat-server.service" "$STAGE/lib/systemd/system/uchat-server.service"
install -m 0644 "$ROOT/packaging/server/uchat-admin.service" "$STAGE/lib/systemd/system/uchat-admin.service"
install -m 0644 "$ROOT/config.toml.example" "$STAGE/usr/share/uchat/config.toml.example"
install -m 0644 "$ROOT/LICENSE" "$STAGE/usr/share/doc/uchat-server/LICENSE"

cat > "$STAGE/DEBIAN/control" <<CONTROL
Package: uchat-server
Version: ${VERSION}-1
Section: net
Priority: optional
Architecture: ${ARCH}
Maintainer: DingVero <DingVero@outlook.com>
Homepage: https://github.com/DingWH03/uchat
Depends: libc6 (>= 2.31), libgcc-s1, libstdc++6, libssl3 | libssl3t64, ca-certificates
Recommends: postgresql | mysql-server, redis-server, nginx
Description: Uchat realtime messaging server and admin proxy
 Uchat axum server with PostgreSQL/MySQL migrations, Redis sessions/cache/events,
 object storage support and the internal admin panel proxy. Config is installed
 under /etc/uchat/config.toml by postinst; edit credentials before starting.
CONTROL

cat > "$STAGE/DEBIAN/postinst" <<'POSTINST'
#!/bin/sh
set -e
if ! getent group uchat >/dev/null 2>&1; then
  groupadd --system uchat >/dev/null 2>&1 || true
fi
if ! getent passwd uchat >/dev/null 2>&1; then
  useradd --system --gid uchat --home-dir /var/lib/uchat --shell /usr/sbin/nologin uchat >/dev/null 2>&1 || true
fi
install -d -o uchat -g uchat -m 0750 /var/lib/uchat /var/lib/uchat/data /var/log/uchat
install -d -o root -g uchat -m 0750 /etc/uchat
if [ ! -f /etc/uchat/config.toml ]; then
  install -o root -g uchat -m 0640 /usr/share/uchat/config.toml.example /etc/uchat/config.toml
  echo "uchat-server: 已生成 /etc/uchat/config.toml 模板，请先填写数据库/Redis/S3 凭据后再启动：" >&2
  echo "  systemctl enable --now uchat-server uchat-admin" >&2
fi
if command -v systemctl >/dev/null 2>&1; then
  systemctl daemon-reload >/dev/null 2>&1 || true
fi
POSTINST
chmod 0755 "$STAGE/DEBIAN/postinst"

cat > "$STAGE/DEBIAN/prerm" <<'PRERM'
#!/bin/sh
set -e
if [ "$1" = "remove" ] || [ "$1" = "deconfigure" ]; then
  if command -v systemctl >/dev/null 2>&1; then
    systemctl disable --now uchat-admin.service uchat-server.service >/dev/null 2>&1 || true
  fi
fi
PRERM
chmod 0755 "$STAGE/DEBIAN/prerm"

cat > "$STAGE/DEBIAN/postrm" <<'POSTRM'
#!/bin/sh
set -e
if [ "$1" = "purge" ]; then
  rm -rf /etc/uchat /var/lib/uchat /var/log/uchat
  if getent passwd uchat >/dev/null 2>&1; then
    userdel uchat >/dev/null 2>&1 || true
  fi
  if getent group uchat >/dev/null 2>&1; then
    groupdel uchat >/dev/null 2>&1 || true
  fi
fi
if command -v systemctl >/dev/null 2>&1; then
  systemctl daemon-reload >/dev/null 2>&1 || true
fi
POSTRM
chmod 0755 "$STAGE/DEBIAN/postrm"

chmod 0755 "$STAGE"
mkdir -p "$ROOT/dist"
OUT="$ROOT/dist/uchat-server_${VERSION}-1_${ARCH}.deb"
dpkg-deb --build --root-owner-group "$STAGE" "$OUT"
echo "built $OUT"
