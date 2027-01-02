#!/usr/bin/env python3
"""汇总发布版本、协议版本、数据库 schema 与最低客户端版本。

用法：
  python3 tools/version_info.py          # 文本信息
  python3 tools/version_info.py --json   # JSON
  python3 tools/version_info.py --markdown  # Release Notes 兼容性表格
"""
from __future__ import annotations

import json
import re
import sys
from pathlib import Path

ROOT = Path(__file__).resolve().parent.parent
RELEASE = (ROOT / "VERSION").read_text(encoding="utf-8").strip()

frame_text = (ROOT / "crate/uchat_model/src/frame.rs").read_text(encoding="utf-8")
m = re.search(r"pub const VERSION:\s*u8\s*=\s*(\d+)\s*;", frame_text)
if not m:
    raise SystemExit("无法从 frame.rs 解析协议版本")
protocol = int(m.group(1))

mig_text = (ROOT / "bin/server/src/db/migrations.rs").read_text(encoding="utf-8")
block = mig_text.split("const POSTGRES_MIGRATIONS", 1)[1].split("];", 1)[0]
entries = re.findall(r'\(\s*(\d+)\s*,\s*"([^"]+)"\s*,\s*include_str!', block)
if not entries:
    raise SystemExit("无法解析 PostgreSQL 迁移版本")
db_schema = max(int(v) for v, _ in entries)

cfg_text = (ROOT / "config.toml.example").read_text(encoding="utf-8")
min_client_match = re.search(r'(?m)^min_client_version\s*=\s*"([^"]+)"', cfg_text)
if not min_client_match:
    raise SystemExit("config.toml.example 缺少 min_client_version")
min_client = min_client_match.group(1)
upgrade_match = re.search(r'(?m)^upgrade_url\s*=\s*"([^"]+)"', cfg_text)
upgrade_url = upgrade_match.group(1) if upgrade_match else "https://github.com/DingWH03/uchat/releases/latest"

info = {
    "release": RELEASE,
    "protocol": protocol,
    "db_schema": db_schema,
    "min_client": min_client,
    "upgrade_url": upgrade_url,
}

mode = sys.argv[1] if len(sys.argv) > 1 else "--text"
if mode == "--json":
    print(json.dumps(info, ensure_ascii=False, indent=2))
elif mode == "--markdown":
    print("\n## 版本与兼容性\n")
    print("| 项目 | 值 |")
    print("|------|----|")
    print(f"| 发布版本 | `{RELEASE}` |")
    print(f"| 协议版本 | `v{protocol}` |")
    print(f"| 数据库 Schema | `v{db_schema}` |")
    print(f"| 最低客户端版本 | `{min_client}` |")
    print(f"| 升级地址 | {upgrade_url} |")
else:
    print(f"release={RELEASE} protocol=v{protocol} db_schema=v{db_schema} min_client={min_client}")
