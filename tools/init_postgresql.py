"""手工执行 PostgreSQL 迁移。

服务端启动时会自动执行相同的 `bin/server/migrations/postgres/*.sql`
并记录到 `_uchat_migrations`；本脚本复用同一批迁移文件，便于 CI/运维在没有
启动服务时初始化或升级数据库，避免手工维护的 DDL 与迁移漂移。
"""

import os
import re
from pathlib import Path

import psycopg

try:
    import tomllib  # Python 3.11+
except ModuleNotFoundError:
    import tomli as tomllib  # pip install tomli

CONFIG_PATH = os.getenv("CONFIG_PATH", "config.toml")
MIGRATIONS_DIR = Path(__file__).resolve().parent.parent / "bin/server/migrations/postgres"


def load_config(path: str) -> dict:
    with open(path, "rb") as f:
        return tomllib.load(f)


def parse_postgres_url(url: str) -> dict:
    if not url.startswith("postgresql://"):
        raise ValueError("DATABASE.url 必须以 postgresql:// 开头")
    body = url.replace("postgresql://", "", 1)
    if "@" not in body or "/" not in body:
        raise ValueError("DATABASE.url 格式错误，应为 postgresql://user:pass@host:port/db")
    credentials, host_db = body.split("@", 1)
    if ":" not in credentials:
        raise ValueError("DATABASE.url 缺少密码部分，应为 user:password")
    user, password = credentials.split(":", 1)
    host_port, db = host_db.split("/", 1)
    if ":" in host_port:
        host, port = host_port.split(":", 1)
        port = int(port)
    else:
        host, port = host_port, 5432
    return {
        "user": user,
        "password": password,
        "host": host,
        "port": port,
        "database": db,
    }


def split_sql(sql: str) -> list[str]:
    """按分号拆分 SQL，保留 $$ 美元引号与单引号内的分号。"""
    statements: list[str] = []
    current: list[str] = []
    i = 0
    n = len(sql)
    quote: str | None = None
    while i < n:
        ch = sql[i]
        if quote is not None:
            current.append(ch)
            if quote == "$":
                # 已在进入时定位到 $$ 或 $tag$
                pass
            elif ch == quote:
                if ch == "'" and i + 1 < n and sql[i + 1] == "'":
                    current.append(sql[i + 1])
                    i += 2
                    continue
                quote = None
            i += 1
            continue
        if ch == "-" and sql.startswith("--", i):
            end = sql.find("\n", i)
            if end == -1:
                current.append(sql[i:])
                break
            current.append(sql[i : end + 1])
            i = end + 1
            continue
        if ch == "'":
            quote = "'"
            current.append(ch)
            i += 1
            continue
        if ch == "$":
            match = re.match(r"\$[A-Za-z0-9_]*\$", sql[i:])
            if match:
                tag = match.group(0)
                end = sql.find(tag, i + len(tag))
                if end == -1:
                    current.append(sql[i:])
                    break
                current.append(sql[i : end + len(tag)])
                i = end + len(tag)
                continue
        if ch == ";":
            current.append(ch)
            statement = "".join(current).strip()
            if statement:
                statements.append(statement)
            current = []
            i += 1
            continue
        current.append(ch)
        i += 1
    tail = "".join(current).strip()
    if tail:
        statements.append(tail)
    return statements


def migrate(connection: psycopg.Connection) -> None:
    with connection.cursor() as cursor:
        cursor.execute(
            """
            CREATE TABLE IF NOT EXISTS _uchat_migrations (
                version INTEGER PRIMARY KEY,
                name TEXT NOT NULL,
                applied_at TIMESTAMP NOT NULL DEFAULT CURRENT_TIMESTAMP
            )
            """
        )
        connection.commit()
        for path in sorted(MIGRATIONS_DIR.glob("*.sql")):
            match = re.match(r"^(\d+)_(.+)\.sql$", path.name)
            if not match:
                continue
            version = int(match.group(1))
            name = match.group(2)
            cursor.execute(
                "SELECT version FROM _uchat_migrations WHERE version = %s", (version,)
            )
            if cursor.fetchone() is not None:
                continue
            print(f"应用迁移 {version}-{name} ({path.name})")
            for statement in split_sql(path.read_text(encoding="utf-8")):
                if statement.strip():
                    cursor.execute(statement)
            cursor.execute(
                "INSERT INTO _uchat_migrations (version, name) VALUES (%s, %s)",
                (version, name),
            )
            connection.commit()

        cursor.execute("ALTER SEQUENCE IF EXISTS users_id_seq RESTART WITH 10000000;")
        cursor.execute("ALTER SEQUENCE IF EXISTS ugroups_id_seq RESTART WITH 10000000;")
        connection.commit()


def main() -> None:
    cfg = load_config(CONFIG_PATH)
    db_type = (cfg.get("database", {}).get("type") or "").lower()
    db_url = cfg.get("database", {}).get("url")
    if db_type != "postgres":
        raise ValueError('仅支持 PostgreSQL：请在 [database] 中设置 type = "postgres"')
    if not db_url:
        raise ValueError("[database].url 未设置")
    db = parse_postgres_url(db_url)
    print("解析成功：", {k: (v if k != "password" else "***") for k, v in db.items()})
    with psycopg.connect(
        host=db["host"],
        user=db["user"],
        password=db["password"],
        dbname=db["database"],
        port=db["port"],
    ) as connection:
        migrate(connection)
    print("PostgreSQL 迁移完成")


if __name__ == "__main__":
    main()
