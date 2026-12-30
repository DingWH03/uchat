#!/bin/bash
set -e

SCRIPT_DIR="$(cd "$(dirname "${BASH_SOURCE[0]}")" && pwd)"
ROOT_DIR="$(cd "$SCRIPT_DIR/../.." && pwd)"

echo "Building Flutter app (cargokit builds the Rust bridge automatically)..."
cd "$SCRIPT_DIR"
flutter --no-version-check pub get --enforce-lockfile
flutter --no-version-check build linux --release

echo "Done! Run with: $SCRIPT_DIR/build/linux/x64/release/bundle/uchat_app"
