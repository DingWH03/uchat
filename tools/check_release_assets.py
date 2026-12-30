#!/usr/bin/env python3
"""校验发布目录中的服务端/客户端产物是否齐全且非空。"""
from pathlib import Path
import sys

ROOT = Path(__file__).resolve().parent.parent


def main() -> int:
    if len(sys.argv) != 2:
        print("usage: check_release_assets.py <dist-dir>", file=sys.stderr)
        return 2
    dist = Path(sys.argv[1])
    version = (ROOT / "VERSION").read_text(encoding="utf-8").strip()
    required = [
        f"Uchat_{version}_linux-x64.tar.gz",
        f"Uchat_{version}_linux-x86_64.AppImage",
        f"Uchat_{version}-1_amd64.deb",
        f"Uchat_{version}_windows-x64-portable.zip",
        f"Uchat_{version}_windows-x64-portable.exe",
        f"Uchat_{version}_windows-x64-setup.exe",
        f"uchat-server_{version}_linux-x64.tar.gz",
        f"uchat-server_{version}-1_amd64.deb",
        "install-server.sh",
    ]
    errors = []
    for name in required:
        path = dist / name
        if not path.is_file() or path.stat().st_size == 0:
            errors.append(f"missing or empty: {name}")
    apks = list(dist.glob(f"Uchat_{version}_android-*.apk"))
    if not apks:
        errors.append(f"missing Android APK: Uchat_{version}_android-*.apk")
    for apk in apks:
        if apk.stat().st_size == 0:
            errors.append(f"empty APK: {apk.name}")
    if errors:
        print("\n".join(errors), file=sys.stderr)
        return 1
    print(f"release assets OK for {version}: {len(required) + len(apks)} files")
    return 0


if __name__ == "__main__":
    sys.exit(main())
