#!/usr/bin/env python3
"""修复 FRB 2.13 在虚拟 workspace 中生成的 loader stem。

flutter_rust_bridge_codegen 2.13 通过 `cargo metadata` 的 root_package 推导
动态库名；当 `flutter/uchat_app/rust` 是根 workspace 成员时 root 为 None，
会退化为 `stem: 'UNKNOWN'`，导致运行时找不到 Rust 动态库。该脚本把生成文件
中的 loader stem 修正为 `uchat_app_native`，并可由 CI 校验。
"""

from pathlib import Path
import sys

ROOT = Path(__file__).resolve().parent.parent
DART = ROOT / "flutter/uchat_app/lib/src/rust/api/frb_generated.dart"
RUST = ROOT / "flutter/uchat_app/rust/src/frb_generated.rs"
PUBSPEC = ROOT / "flutter/uchat_app/pubspec.yaml"
EXPECTED_STEM = "uchat_app_native"


def main() -> int:
    if not DART.exists() or not RUST.exists():
        print("error: FRB generated files are missing", file=sys.stderr)
        return 1
    if "--fix" in sys.argv:
        dart = DART.read_text(encoding="utf-8")
        fixed = dart.replace("stem: 'UNKNOWN'", f"stem: '{EXPECTED_STEM}'")
        fixed = fixed.replace('stem: "UNKNOWN"', f'stem: "{EXPECTED_STEM}"')
        if fixed != dart:
            DART.write_text(fixed, encoding="utf-8")
            print(f"fixed FRB loader stem -> {EXPECTED_STEM}")
        return 0
    dart = DART.read_text(encoding="utf-8")
    if "UNKNOWN" in dart:
        print("error: FRB generated Dart contains UNKNOWN loader stem; run tools/fix_frb_loader.py --fix", file=sys.stderr)
        return 1
    if f"stem: '{EXPECTED_STEM}'" not in dart and f'stem: "{EXPECTED_STEM}"' not in dart:
        print(f"error: FRB loader stem is not {EXPECTED_STEM}", file=sys.stderr)
        return 1
    if "ioDirectory: 'rust/target/release/'" not in dart:
        print("error: FRB loader ioDirectory changed", file=sys.stderr)
        return 1
    pub_version = None
    for line in PUBSPEC.read_text(encoding="utf-8").splitlines():
        if line.strip().startswith("flutter_rust_bridge:"):
            pub_version = line.split(":", 1)[1].strip().strip('"')
            break
    dart_version = None
    for line in dart.splitlines():
        if line.strip().startswith("String get codegenVersion =>"):
            dart_version = line.split("'", 2)[1]
            break
    rust_version = None
    for line in RUST.read_text(encoding="utf-8").splitlines():
        if "FLUTTER_RUST_BRIDGE_CODEGEN_VERSION" in line:
            parts = line.split('"')
            if len(parts) >= 2:
                rust_version = parts[1]
            break
    if not pub_version or pub_version != dart_version or dart_version != rust_version:
        print(
            f"error: FRB version mismatch pubspec={pub_version} dart={dart_version} rust={rust_version}",
            file=sys.stderr,
        )
        return 1
    print(f"FRB generated binding check OK (v{dart_version}, stem {EXPECTED_STEM})")
    return 0


if __name__ == "__main__":
    sys.exit(main())
