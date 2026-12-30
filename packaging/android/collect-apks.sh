#!/usr/bin/env bash
# Collect Flutter split-per-abi release APKs into dist/ with stable names and
# verify the Rust bridge library is packaged in each APK.
set -euo pipefail

ROOT="$(cd "$(dirname "$0")/../.." && pwd)"
VERSION="$(tr -d '[:space:]' < "$ROOT/VERSION")"
APK_DIR="$ROOT/flutter/uchat_app/build/app/outputs/flutter-apk"
DIST="$ROOT/dist"
mkdir -p "$DIST"

shopt -s nullglob
apks=()
for apk in "$APK_DIR"/app-*-release.apk "$APK_DIR"/app-release.apk; do
  [[ -f "$apk" ]] && apks+=("$apk")
done
[[ ${#apks[@]} -gt 0 ]] || { echo "error: no release APK found under $APK_DIR" >&2; exit 1; }

for apk in "${apks[@]}"; do
  base="$(basename "$apk")"
  if [[ "$base" == "app-release.apk" ]]; then
    abi="universal"
  else
    abi="${base#app-}"
    abi="${abi%-release.apk}"
  fi
  if ! unzip -l "$apk" | grep -q 'lib/.*/libuchat_app_native\.so'; then
    echo "error: $base is missing libuchat_app_native.so" >&2
    exit 1
  fi
  out="$DIST/Uchat_${VERSION}_android-${abi}.apk"
  cp -f "$apk" "$out"
  echo "built $out"
done
