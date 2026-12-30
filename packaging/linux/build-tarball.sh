#!/usr/bin/env bash
# Package the built Flutter Linux bundle as a portable tar.gz.
#   flutter build linux --release
#   ./packaging/linux/build-tarball.sh [x64]
set -euo pipefail

ROOT="$(cd "$(dirname "$0")/../.." && pwd)"
FLUTTER_ARCH="${1:-x64}"
BUNDLE="$ROOT/flutter/uchat_app/build/linux/$FLUTTER_ARCH/release/bundle"
VERSION="$(tr -d '[:space:]' < "$ROOT/VERSION")"
STAGE="$(mktemp -d)"
trap 'rm -rf "$STAGE"' EXIT

[[ -x "$BUNDLE/uchat_app" ]] || { echo "error: missing Flutter Linux bundle at $BUNDLE" >&2; exit 1; }
[[ -f "$BUNDLE/lib/libuchat_app_native.so" ]] || {
  echo "error: Rust bridge library missing from bundle (build with cargokit enabled)" >&2
  exit 1
}

mkdir -p "$STAGE/Uchat"
cp -a "$BUNDLE/." "$STAGE/Uchat/"
cat > "$STAGE/Uchat/uchat" <<'LAUNCH'
#!/bin/sh
HERE="$(dirname "$(readlink -f "$0")")"
export LD_LIBRARY_PATH="$HERE/lib:${LD_LIBRARY_PATH:-}"
exec "$HERE/uchat_app" "$@"
LAUNCH
chmod 0755 "$STAGE/Uchat/uchat"
install -m 0644 "$ROOT/packaging/common/uchat.desktop" "$STAGE/Uchat/uchat.desktop"
install -m 0644 "$ROOT/packaging/common/uchat.png" "$STAGE/Uchat/uchat.png"
install -m 0644 "$ROOT/LICENSE" "$STAGE/Uchat/LICENSE"

mkdir -p "$ROOT/dist"
OUT="$ROOT/dist/Uchat_${VERSION}_linux-${FLUTTER_ARCH}.tar.gz"
tar -C "$STAGE" -czf "$OUT" Uchat
echo "built $OUT"
