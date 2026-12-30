#!/usr/bin/env bash
# Build the portable Linux server archive containing uchat-server, uchat-admin,
# config template, systemd units and the installer script.
set -euo pipefail

ROOT="$(cd "$(dirname "$0")/../.." && pwd)"
ARCH="${1:-x64}"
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

NAME="uchat-server_${VERSION}_linux-${ARCH}"
PKG="$STAGE/$NAME"
mkdir -p "$PKG/bin" "$PKG/systemd"
install -m 0755 "$SERVER" "$PKG/bin/uchat-server"
install -m 0755 "$ADMIN" "$PKG/bin/uchat-admin"
install -m 0644 "$ROOT/config.toml.example" "$PKG/config.toml.example"
install -m 0644 "$ROOT/packaging/server/uchat-server.service" "$PKG/systemd/uchat-server.service"
install -m 0644 "$ROOT/packaging/server/uchat-admin.service" "$PKG/systemd/uchat-admin.service"
install -m 0755 "$ROOT/deploy/install-server.sh" "$PKG/install-server.sh"
install -m 0644 "$ROOT/LICENSE" "$PKG/LICENSE"
cat > "$PKG/README.txt" <<README
Uchat server ${VERSION} (${ARCH})

Recommended install:
  sudo ./install-server.sh --archive "$(basename "$0")"

Or from the release URL:
  curl -fsSL https://raw.githubusercontent.com/DingWH03/uchat/v${VERSION}/deploy/install-server.sh | sudo bash

See docs/deployment.md for PostgreSQL/MySQL/Redis/S3 configuration, systemd
service management, reverse proxy and upgrade/uninstall instructions.
README

mkdir -p "$ROOT/dist"
OUT="$ROOT/dist/${NAME}.tar.gz"
tar -C "$STAGE" -czf "$OUT" "$NAME"
echo "built $OUT"
