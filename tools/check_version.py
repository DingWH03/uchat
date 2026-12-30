#!/usr/bin/env python3
"""校验 VERSION、Cargo 包与 Flutter pubspec 版本一致。"""
from pathlib import Path
import re
import sys

ROOT = Path(__file__).resolve().parent.parent
version = (ROOT / "VERSION").read_text(encoding="utf-8").strip()
if not re.fullmatch(r"\d+\.\d+\.\d+", version):
    print(f"VERSION 格式非法: {version!r}")
    sys.exit(1)

errors = []
cargo_files = [
    "bin/server/Cargo.toml",
    "bin/admin/Cargo.toml",
    "lib/uchat_client/Cargo.toml",
    "crate/uchat_model/Cargo.toml",
    "crate/uchat_logging/Cargo.toml",
    "flutter/uchat_app/rust/Cargo.toml",
]
for rel in cargo_files:
    text = (ROOT / rel).read_text(encoding="utf-8")
    match = re.search(r'(?m)^version\s*=\s*"([^"]+)"', text)
    if not match or match.group(1) != version:
        errors.append(f"{rel}: 版本应为 {version}，实际 {match.group(1) if match else '缺失'}")

pubspec = (ROOT / "flutter/uchat_app/pubspec.yaml").read_text(encoding="utf-8")
match = re.search(r"(?m)^version:\s*([^\s+]+)", pubspec)
if not match or match.group(1) != version:
    errors.append(f"flutter/uchat_app/pubspec.yaml: 版本应为 {version}，实际 {match.group(1) if match else '缺失'}")

if len(sys.argv) > 1:
    tag = sys.argv[1].strip()
    tag_version = tag[1:] if tag.startswith("v") else tag
    if tag_version != version:
        errors.append(f"发布 tag/参数 {tag!r} 与 VERSION {version} 不一致")

if errors:
    print("\n".join(errors))
    sys.exit(1)
print(f"版本一致: {version}")
