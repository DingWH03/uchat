#!/usr/bin/env bash
# Package the Flutter Linux desktop bundle as a .deb.
#   flutter build linux --release
#   ./packaging/linux/build-deb.sh [amd64] [x64]
set -euo pipefail

ROOT="$(cd "$(dirname "$0")/../.." && pwd)"
ARCH="${1:-amd64}"
FLUTTER_ARCH="${2:-x64}"
BUNDLE="$ROOT/flutter/uchat_app/build/linux/$FLUTTER_ARCH/release/bundle"
VERSION="$(tr -d '[:space:]' < "$ROOT/VERSION")"
STAGE="$(mktemp -d)"
trap 'rm -rf "$STAGE"' EXIT

[[ -x "$BUNDLE/uchat_app" ]] || { echo "error: missing Flutter Linux bundle at $BUNDLE" >&2; exit 1; }
[[ -f "$BUNDLE/lib/libuchat_app_native.so" ]] || {
  echo "error: Rust bridge library missing from bundle (build with cargokit enabled)" >&2
  exit 1
}

mkdir -p "$STAGE/DEBIAN" "$STAGE/usr/bin" "$STAGE/usr/lib/uchat" \
  "$STAGE/usr/share/applications" "$STAGE/usr/share/icons/hicolor/256x256/apps" \
  "$STAGE/usr/share/doc/uchat"
cp -a "$BUNDLE/." "$STAGE/usr/lib/uchat/"
cat > "$STAGE/usr/bin/uchat" <<'LAUNCH'
#!/bin/sh
export LD_LIBRARY_PATH="/usr/lib/uchat/lib:${LD_LIBRARY_PATH:-}"
exec /usr/lib/uchat/uchat_app "$@"
LAUNCH
chmod 0755 "$STAGE/usr/bin/uchat"
install -m 0644 "$ROOT/packaging/common/uchat.desktop" "$STAGE/usr/share/applications/uchat.desktop"
install -m 0644 "$ROOT/packaging/common/uchat.png" "$STAGE/usr/share/icons/hicolor/256x256/apps/uchat.png"
install -m 0644 "$ROOT/LICENSE" "$STAGE/usr/share/doc/uchat/LICENSE"
cat > "$STAGE/DEBIAN/control" <<CONTROL
Package: uchat
Version: ${VERSION}-1
Section: net
Priority: optional
Architecture: ${ARCH}
Maintainer: DingVero <DingVero@outlook.com>
Homepage: https://github.com/DingWH03/uchat
Depends: libc6 (>= 2.31), libstdc++6, libgcc-s1, libgtk-3-0, libglib2.0-0, libegl1, libgles2, libasound2, libxkbcommon0, libdbus-1-3
Description: Uchat desktop messaging client
 Flutter desktop client backed by the Rust client core with SQLite cache, WebSocket
 sync, JPush notifications and secure local session storage.
CONTROL
chmod 0755 "$STAGE"
mkdir -p "$ROOT/dist"
OUT="$ROOT/dist/Uchat_${VERSION}-1_${ARCH}.deb"
dpkg-deb --build --root-owner-group "$STAGE" "$OUT"
echo "built $OUT"
