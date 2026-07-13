#!/bin/bash
set -e

SCRIPT_DIR="$(cd "$(dirname "${BASH_SOURCE[0]}")" && pwd)"
RUST_DIR="$SCRIPT_DIR/rust"
FLUTTER_DIR="$SCRIPT_DIR"

echo "Building Rust library..."
cd "$RUST_DIR"
cargo build --release

echo "Building Flutter app..."
cd "$FLUTTER_DIR"
flutter build linux --release

echo "Copying Rust library..."
cp "$RUST_DIR/target/release/libuchat_app_native.so" \
   "$FLUTTER_DIR/build/linux/x64/release/bundle/lib/"

echo "Done! Run with: $FLUTTER_DIR/build/linux/x64/release/bundle/uchat_app"
