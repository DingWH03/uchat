"""手工执行 MySQL 迁移。

复用 `bin/server/migrations/mysql/*.sql` 与服务端相同的 `_uchat_migrations`
记录表，避免手工 DDL 与服务端迁移漂移。
"""

import os
import re
from pathlib import Path

import pymysql

try:
    import tomllib  # Python 3.11+
except ModuleNotFoundError:
    import tomli as tomllib  # pip install tomli

CONFIG_PATH = os.getenv("CONFIG_PATH", "config.toml")
MIGRATIONS_DIR = Path(__file__).resolve().parent.parent / "bin/server/migrations/mysql"


def load_config(path: str) -> dict:
    with open(path, "rb") as f:
        return tomllib.load(f)


def parse_mysql_url(url: str) -> dict:
    if not url.startswith("mysql://"):
        raise ValueError("DATABASE.url 必须以 mysql:// 开头")
    body = url.replace("mysql://", "", 1)
    if "@" not in body or "/" not in body:
        raise ValueError("DATABASE.url 格式错误，应为 mysql://user:pass@host:port/db")
    credentials, host_db = body.split("@", 1)
    if ":" not in credentials:
        raise ValueError("DATABASE.url 缺少密码部分，应为 user:password")
    user, password = credentials.split(":", 1)
    host_port, db = host_db.split("/", 1)
    if ":" in host_port:
        host, port = host_port.split(":", 1)
        port = int(port)
    else:
        host, port = host_port, 3306
    return {
        "user": user,
        "password": password,
        "host": host,
        "port": port,
        "database": db,
    }


def split_sql(sql: str) -> list[str]:
    """拆分 MySQL 语句，保留引号内分号，并把触发器 BEGIN...END 保持为一条。"""
    statements: list[str] = []
    current: list[str] = []
    quote: str | None = None
    i = 0
    n = len(sql)
    while i < n:
        ch = sql[i]
        if quote is not None:
            current.append(ch)
            if ch == "\\" and i + 1 < n:
                current.append(sql[i + 1])
                i += 2
                continue
            if ch == quote:
                if i + 1 < n and sql[i + 1] == quote:
                    current.append(sql[i + 1])
                    i += 2
                    continue
                quote = None
            i += 1
            continue
        if ch in ("'", '"', "`"):
            quote = ch
            current.append(ch)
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
        if ch == ";":
            current.append(ch)
            statement = "".join(current).strip()
            upper = statement.upper()
            is_trigger = upper.startswith("CREATE TRIGGER")
            ends_with_end = bool(upper.split()) and upper.split()[-1].rstrip(";") == "END"
            if is_trigger and not ends_with_end:
                i += 1
                continue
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


def migrate(connection: pymysql.Connection) -> None:
    try:
        with connection.cursor() as cursor:
            cursor.execute(
                """
                CREATE TABLE IF NOT EXISTS _uchat_migrations (
                    version INT PRIMARY KEY,
                    name VARCHAR(255) NOT NULL,
                    applied_at DATETIME NOT NULL DEFAULT CURRENT_TIMESTAMP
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
            cursor.execute("ALTER TABLE users AUTO_INCREMENT = 10000000;")
            cursor.execute("ALTER TABLE ugroups AUTO_INCREMENT = 10000000;")
            connection.commit()
    finally:
        connection.close()


def main() -> None:
    cfg = load_config(CONFIG_PATH)
    db_type = (cfg.get("database", {}).get("type") or "").lower()
    db_url = cfg.get("database", {}).get("url")
    if db_type != "mysql":
        raise ValueError('仅支持 MySQL：请在 [database] 中设置 type = "mysql"')
    if not db_url:
        raise ValueError("[database].url 未设置")
    db = parse_mysql_url(db_url)
    print("解析成功：", {k: (v if k != "password" else "***") for k, v in db.items()})
    connection = pymysql.connect(
        host=db["host"],
        user=db["user"],
        password=db["password"],
        database=db["database"],
        port=db["port"],
        charset="utf8mb4",
        cursorclass=pymysql.cursors.DictCursor,
        autocommit=False,
    )
    migrate(connection)
    print("MySQL 迁移完成")


if __name__ == "__main__":
    main()
