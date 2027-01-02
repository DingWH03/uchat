#!/usr/bin/env python3
"""清理旧 GitHub Release（默认只演练；保留 git tag）。

示例：
  python3 tools/prune_releases.py --keep 1              # 演练
  python3 tools/prune_releases.py --keep 1 --apply      # 实际删除旧 Release 及附件
  python3 tools/prune_releases.py --keep 1 --apply --repo DingWH03/uchat
"""
from __future__ import annotations

import argparse
import json
import subprocess
import sys


def run(cmd: list[str], check: bool = True) -> subprocess.CompletedProcess[str]:
    return subprocess.run(cmd, text=True, capture_output=True, check=check)


def main() -> int:
    parser = argparse.ArgumentParser()
    parser.add_argument("--repo", default="DingWH03/uchat")
    parser.add_argument("--keep", type=int, default=1, help="保留最新 N 个已发布 Release")
    parser.add_argument("--apply", action="store_true", help="真正删除；默认只打印计划")
    args = parser.parse_args()
    if args.keep < 1:
        print("--keep 必须 >= 1", file=sys.stderr)
        return 2
    try:
        proc = run([
            "gh", "release", "list", "-R", args.repo,
            "--limit", "100", "--json", "tagName,isDraft,publishedAt",
        ])
    except FileNotFoundError:
        print("未找到 gh CLI", file=sys.stderr)
        return 1
    releases = json.loads(proc.stdout or "[]")
    published = [r for r in releases if not r.get("isDraft") and r.get("publishedAt")]
    published.sort(key=lambda r: r["publishedAt"], reverse=True)
    keep = published[: args.keep]
    delete = published[args.keep :]
    keep_tags = ", ".join(r["tagName"] for r in keep) or "(none)"
    print(f"keep={args.keep} -> {keep_tags}")
    if not delete:
        print("没有需要清理的旧 Release")
        return 0
    for r in delete:
        tag = r["tagName"]
        print(f"{'DELETE' if args.apply else 'WOULD DELETE'} release {tag} (published {r['publishedAt']})")
        if args.apply:
            # 不传 --cleanup-tag：保留 git tag 作为源码历史
            proc = run(["gh", "release", "delete", tag, "-R", args.repo, "--yes"], check=False)
            if proc.returncode != 0:
                print(f"删除 {tag} 失败: {proc.stderr.strip()}", file=sys.stderr)
                return 1
    return 0


if __name__ == "__main__":
    raise SystemExit(main())
