#!/usr/bin/env bash
# Uchat server installer / uninstaller.
#
# Quick install (root):
#   curl -fsSL https://raw.githubusercontent.com/DingWH03/uchat/v1.0.2/deploy/install-server.sh | sudo bash
#
# Or with a downloaded / local tarball:
#   sudo ./install-server.sh --archive ./uchat-server_1.0.2_linux-x64.tar.gz
#   sudo ./install-server.sh --config /path/to/config.toml
#   sudo ./install-server.sh --uninstall [--purge]
set -euo pipefail

DEFAULT_VERSION="1.0.2"
VERSION="${UCHAT_VERSION:-$DEFAULT_VERSION}"
RELEASE_BASE="${UCHAT_RELEASE_BASE:-https://github.com/DingWH03/uchat/releases/download}"
ARCH=""
ARCHIVE=""
CONFIG_SRC=""
ENABLE=0
NO_START=0
SKIP_CHECKSUM=0
UNINSTALL=0
PURGE=0
TMP_DIR=""

usage() {
  cat <<'USAGE'
Usage: install-server.sh [options]

Options:
  --version <ver>       Release version (default: 1.0.2 or UCHAT_VERSION)
  --arch <x64|arm64>    Binary architecture (default: uname -m)
  --archive <path>      Install from a local uchat-server tarball (offline)
  --config <path>       Install the given file as /etc/uchat/config.toml
  --enable              Enable and start systemd services after install
  --no-start            Never enable/start services automatically
  --skip-checksum       Skip SHA256SUMS verification for downloaded archives
  --uninstall           Stop and remove binaries/systemd units
  --purge               With --uninstall, also remove config/data/logs/user
  -h, --help            Show this help

Manual service start after editing /etc/uchat/config.toml:
  sudo systemctl enable --now uchat-server uchat-admin
USAGE
}

log() { printf '[uchat-install] %s\n' "$*"; }
fail() { printf '[uchat-install] error: %s\n' "$*" >&2; exit 1; }

cleanup() {
  if [[ -n "$TMP_DIR" && -d "$TMP_DIR" ]]; then
    rm -rf "$TMP_DIR"
  fi
}
trap cleanup EXIT

while [[ $# -gt 0 ]]; do
  case "$1" in
    --version) VERSION="${2:?missing value for --version}"; shift 2 ;;
    --arch) ARCH="${2:?missing value for --arch}"; shift 2 ;;
    --archive) ARCHIVE="${2:?missing value for --archive}"; shift 2 ;;
    --config) CONFIG_SRC="${2:?missing value for --config}"; shift 2 ;;
    --enable) ENABLE=1; shift ;;
    --no-start) NO_START=1; shift ;;
    --skip-checksum) SKIP_CHECKSUM=1; shift ;;
    --uninstall) UNINSTALL=1; shift ;;
    --purge) PURGE=1; UNINSTALL=1; shift ;;
    -h|--help) usage; exit 0 ;;
    *) fail "unknown option: $1 (use --help)" ;;
  esac
done

if [[ "$(id -u)" -ne 0 ]]; then
  fail "please run as root (use sudo)"
fi

SYSTEMD_ACTIVE=0
if [[ -d /run/systemd/system ]] && command -v systemctl >/dev/null 2>&1; then
  SYSTEMD_ACTIVE=1
fi

if [[ "$UNINSTALL" == "1" ]]; then
  if [[ "$SYSTEMD_ACTIVE" == "1" ]]; then
    systemctl disable --now uchat-admin.service uchat-server.service >/dev/null 2>&1 || true
  fi
  rm -f /usr/bin/uchat-server /usr/bin/uchat-admin \
    /etc/systemd/system/uchat-server.service /etc/systemd/system/uchat-admin.service \
    /usr/share/uchat/config.toml.example /usr/share/doc/uchat-server/LICENSE
  rmdir /usr/share/uchat /usr/share/doc/uchat-server 2>/dev/null || true
  if [[ "$SYSTEMD_ACTIVE" == "1" ]]; then
    systemctl daemon-reload >/dev/null 2>&1 || true
  fi
  if [[ "$PURGE" == "1" ]]; then
    rm -rf /etc/uchat /var/lib/uchat /var/log/uchat
    if getent passwd uchat >/dev/null 2>&1; then
      userdel uchat >/dev/null 2>&1 || true
    fi
    if getent group uchat >/dev/null 2>&1; then
      groupdel uchat >/dev/null 2>&1 || true
    fi
    log "uninstalled with purge (config/data/logs removed)"
  else
    log "uninstalled binaries/units; kept /etc/uchat, /var/lib/uchat and /var/log/uchat"
    log "run with --purge to remove config/data/logs/user as well"
  fi
  exit 0
fi

if [[ -z "$ARCH" ]]; then
  case "$(uname -m)" in
    x86_64|amd64) ARCH="x64" ;;
    aarch64|arm64) ARCH="arm64" ;;
    *) fail "unsupported architecture $(uname -m); pass --arch x64|arm64" ;;
  esac
fi
[[ "$ARCH" == "x64" || "$ARCH" == "arm64" ]] || fail "unsupported --arch $ARCH (x64|arm64)"

for cmd in tar sha256sum install getent groupadd useradd; do
  command -v "$cmd" >/dev/null 2>&1 || fail "missing required command: $cmd"
done

SCRIPT_DIR=""
if [[ -n "${BASH_SOURCE[0]:-}" && -f "${BASH_SOURCE[0]}" ]]; then
  SCRIPT_DIR="$(cd "$(dirname "${BASH_SOURCE[0]}")" && pwd)"
fi

SRC_DIR=""
if [[ -n "$ARCHIVE" ]]; then
  [[ -f "$ARCHIVE" ]] || fail "archive not found: $ARCHIVE"
  ARCHIVE="$(cd "$(dirname "$ARCHIVE")" && pwd)/$(basename "$ARCHIVE")"
elif [[ -n "$SCRIPT_DIR" && -x "$SCRIPT_DIR/bin/uchat-server" ]]; then
  SRC_DIR="$SCRIPT_DIR"
fi

if [[ -z "$SRC_DIR" ]]; then
  TMP_DIR="$(mktemp -d)"
  if [[ -z "$ARCHIVE" ]]; then
    command -v curl >/dev/null 2>&1 || fail "missing required command: curl"
    TARBALL="uchat-server_${VERSION}_linux-${ARCH}.tar.gz"
    URL="${RELEASE_BASE%/}/v${VERSION}/${TARBALL}"
    log "downloading $URL"
    curl -fL --retry 3 --retry-delay 2 -o "$TMP_DIR/$TARBALL" "$URL" ||
      fail "download failed: $URL"
    ARCHIVE="$TMP_DIR/$TARBALL"
    if [[ "$SKIP_CHECKSUM" != "1" ]]; then
      CHECKSUM_URL="${RELEASE_BASE%/}/v${VERSION}/SHA256SUMS"
      if curl -fsSL --retry 3 -o "$TMP_DIR/SHA256SUMS" "$CHECKSUM_URL"; then
        if ! grep -F "  ${TARBALL}" "$TMP_DIR/SHA256SUMS" >"$TMP_DIR/entry.sha256"; then
          fail "SHA256SUMS does not contain $TARBALL"
        fi
        (cd "$TMP_DIR" && sha256sum -c entry.sha256 >/dev/null) ||
          fail "checksum verification failed for $TARBALL"
        log "checksum verified"
      else
        fail "could not download SHA256SUMS (use --skip-checksum only for local testing)"
      fi
    fi
  fi
  log "extracting $(basename "$ARCHIVE")"
  tar -xzf "$ARCHIVE" -C "$TMP_DIR"
  SRC_DIR="$(find "$TMP_DIR" -mindepth 1 -maxdepth 2 -type d -name 'uchat-server_*' | head -n 1)"
  [[ -n "$SRC_DIR" && -x "$SRC_DIR/bin/uchat-server" ]] ||
    fail "archive does not contain bin/uchat-server"
fi

for file in bin/uchat-server bin/uchat-admin systemd/uchat-server.service systemd/uchat-admin.service config.toml.example; do
  [[ -f "$SRC_DIR/$file" ]] || fail "package is missing $file"
done

log "installing Uchat server ${VERSION} (${ARCH})"
if ! getent group uchat >/dev/null 2>&1; then
  groupadd --system uchat
fi
if ! getent passwd uchat >/dev/null 2>&1; then
  useradd --system --gid uchat --home-dir /var/lib/uchat --shell /usr/sbin/nologin uchat
fi

install -d -o uchat -g uchat -m 0750 /var/lib/uchat /var/lib/uchat/data /var/log/uchat
install -d -o root -g uchat -m 0750 /etc/uchat
install -d -m 0755 /usr/share/uchat /usr/share/doc/uchat-server
install -d -m 0755 /etc/systemd/system

install -m 0755 "$SRC_DIR/bin/uchat-server" /usr/bin/uchat-server
install -m 0755 "$SRC_DIR/bin/uchat-admin" /usr/bin/uchat-admin
install -m 0644 "$SRC_DIR/config.toml.example" /usr/share/uchat/config.toml.example
install -m 0644 "$SRC_DIR/systemd/uchat-server.service" /etc/systemd/system/uchat-server.service
install -m 0644 "$SRC_DIR/systemd/uchat-admin.service" /etc/systemd/system/uchat-admin.service
if [[ -f "$SRC_DIR/LICENSE" ]]; then
  install -m 0644 "$SRC_DIR/LICENSE" /usr/share/doc/uchat-server/LICENSE
fi

CONFIG_READY=0
if [[ -n "$CONFIG_SRC" ]]; then
  [[ -f "$CONFIG_SRC" ]] || fail "config file not found: $CONFIG_SRC"
  install -o root -g uchat -m 0640 "$CONFIG_SRC" /etc/uchat/config.toml
  CONFIG_READY=1
  log "installed config to /etc/uchat/config.toml"
elif [[ -f /etc/uchat/config.toml ]]; then
  if ! cmp -s /etc/uchat/config.toml /usr/share/uchat/config.toml.example; then
    CONFIG_READY=1
  fi
else
  install -o root -g uchat -m 0640 "$SRC_DIR/config.toml.example" /etc/uchat/config.toml
fi

if [[ "$SYSTEMD_ACTIVE" == "1" ]]; then
  systemctl daemon-reload
  if [[ "$NO_START" != "1" && ( "$ENABLE" == "1" || "$CONFIG_READY" == "1" ) ]]; then
    systemctl enable --now uchat-server.service uchat-admin.service
    log "services enabled and started"
    if command -v systemctl >/dev/null 2>&1; then
      systemctl --no-pager --full status uchat-server.service uchat-admin.service || true
    fi
  else
    log "services installed but not started."
    log "edit /etc/uchat/config.toml (database/Redis/S3 credentials) then run:"
    log "  sudo systemctl enable --now uchat-server uchat-admin"
  fi
else
  log "systemd is not running in this environment; installed files only."
  log "start manually with CONFIG_PATH=/etc/uchat/config.toml UCHAT_LOG_DIR=/var/log/uchat /usr/bin/uchat-server"
fi

log "install complete."
log "health check:  curl http://127.0.0.1:25597/healthz"
log "admin proxy:   http://127.0.0.1:25600/admin/ (bind to localhost; expose via HTTPS reverse proxy)"
log "uninstall:     sudo $0 --uninstall   (add --purge to remove config/data/logs)"
