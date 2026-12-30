#!/usr/bin/env python3
"""打印 CHANGELOG.md 中指定版本的发布说明。"""
from pathlib import Path
import re
import sys

ROOT = Path(__file__).resolve().parent.parent


def main() -> int:
    if len(sys.argv) != 2:
        print("usage: extract_changelog.py <version>", file=sys.stderr)
        return 2
    version = sys.argv[1].lstrip("v")
    lines = (ROOT / "CHANGELOG.md").read_text(encoding="utf-8").splitlines()
    start = None
    for i, line in enumerate(lines):
        if re.match(rf"^## \[{re.escape(version)}\](?:\s|$)", line):
            start = i + 1
            break
    if start is None:
        print(f"error: CHANGELOG missing section for {version}", file=sys.stderr)
        return 1
    end = len(lines)
    for i in range(start, len(lines)):
        if lines[i].startswith("## ["):
            end = i
            break
    text = "\n".join(lines[start:end]).strip()
    if not text:
        print(f"error: CHANGELOG section for {version} is empty", file=sys.stderr)
        return 1
    print(text)
    return 0


if __name__ == "__main__":
    sys.exit(main())
