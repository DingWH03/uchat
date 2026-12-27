import os

import psycopg

# --- 读取 config.toml ---
try:
    import tomllib  # Python 3.11+
except ModuleNotFoundError:
    import tomli as tomllib  # pip install tomli

CONFIG_PATH = os.getenv("CONFIG_PATH", "config.toml")


def load_config(path: str) -> dict:
    with open(path, "rb") as f:
        cfg = tomllib.load(f)
    return cfg


def parse_postgres_url(url: str) -> dict:
    """
    解析形如 postgresql://user:pass@host:port/db 的连接串
    """
    if not url.startswith("postgresql://"):
        raise ValueError("DATABASE.url 必须以 postgresql:// 开头")

    body = url.replace("postgresql://", "", 1)
    if "@" not in body or "/" not in body:
        raise ValueError(
            "DATABASE.url 格式错误，应为 postgresql://user:pass@host:port/db"
        )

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


cfg = load_config(CONFIG_PATH)

# --- 数据库配置 ---
db_type = (cfg.get("database", {}).get("type") or "").lower()
db_url = cfg.get("database", {}).get("url")
if db_type != "postgres":
    raise ValueError('仅支持 PostgreSQL：请在 [database] 中设置 type = "postgres"')
if not db_url:
    raise ValueError("[database].url 未设置")

db_config = parse_postgres_url(db_url)
print("解析成功：", db_config)

# --- SQL 定义 ---
SQL_CREATE_TYPES = [
    """
    DO $$ BEGIN
        CREATE TYPE role_type AS ENUM ('admin', 'user');
    EXCEPTION
        WHEN duplicate_object THEN NULL;
    END $$;
    """,
    """
    DO $$ BEGIN
        CREATE TYPE message_type AS ENUM ('text', 'image', 'file', 'video', 'audio');
    EXCEPTION
        WHEN duplicate_object THEN NULL;
    END $$;
    """,
]

SQL_CREATE_TABLES = [
    # users
    """
    CREATE TABLE IF NOT EXISTS users (
        id SERIAL PRIMARY KEY,
        username VARCHAR(255) NOT NULL,
        password_hash VARCHAR(255) NOT NULL,
        role role_type NOT NULL DEFAULT 'user',
        bio VARCHAR(256),
        avatar_url VARCHAR(255),
        friends_updated_at TIMESTAMP DEFAULT CURRENT_TIMESTAMP,
        groups_updated_at TIMESTAMP DEFAULT CURRENT_TIMESTAMP
    );
    """,
    # messages (private)
    """
    CREATE TABLE IF NOT EXISTS messages (
        id BIGSERIAL PRIMARY KEY,
        sender_id INTEGER NOT NULL,
        receiver_id INTEGER NOT NULL,
        message_type message_type NOT NULL,
        message TEXT NOT NULL,
        timestamp BIGINT NOT NULL DEFAULT 0,
        FOREIGN KEY (sender_id) REFERENCES users(id) ON DELETE CASCADE,
        FOREIGN KEY (receiver_id) REFERENCES users(id) ON DELETE CASCADE
    );
    """,
    # friendships
    """
    CREATE TABLE IF NOT EXISTS friendships (
        user_id INTEGER NOT NULL,
        friend_id INTEGER NOT NULL,
        created_at TIMESTAMP DEFAULT CURRENT_TIMESTAMP,
        PRIMARY KEY (user_id, friend_id),
        FOREIGN KEY (user_id) REFERENCES users(id) ON DELETE CASCADE,
        FOREIGN KEY (friend_id) REFERENCES users(id) ON DELETE CASCADE
    );
    """,
    # ugroups
    """
    CREATE TABLE IF NOT EXISTS ugroups (
        id SERIAL PRIMARY KEY,
        name VARCHAR(255) NOT NULL,
        creator_id INTEGER NOT NULL,
        description VARCHAR(256),
        avatar_url VARCHAR(255),
        created_at TIMESTAMP DEFAULT CURRENT_TIMESTAMP,
        FOREIGN KEY (creator_id) REFERENCES users(id) ON DELETE CASCADE
    );
    """,
    # group_members
    """
    CREATE TABLE IF NOT EXISTS group_members (
        group_id INTEGER NOT NULL,
        user_id INTEGER NOT NULL,
        joined_at TIMESTAMP DEFAULT CURRENT_TIMESTAMP,
        PRIMARY KEY (group_id, user_id),
        FOREIGN KEY (group_id) REFERENCES ugroups(id) ON DELETE CASCADE,
        FOREIGN KEY (user_id) REFERENCES users(id) ON DELETE CASCADE
    );
    """,
    # ugroup_messages
    """
    CREATE TABLE IF NOT EXISTS ugroup_messages (
        id BIGSERIAL PRIMARY KEY,
        group_id INTEGER NOT NULL,
        sender_id INTEGER NOT NULL,
        message_type message_type NOT NULL DEFAULT 'text',
        message TEXT NOT NULL,
        timestamp BIGINT NOT NULL DEFAULT 0,
        FOREIGN KEY (group_id) REFERENCES ugroups(id) ON DELETE CASCADE,
        FOREIGN KEY (sender_id) REFERENCES users(id) ON DELETE CASCADE
    );
    """,
    # view
    """
    CREATE OR REPLACE VIEW recent_private_messages_view AS
    SELECT
        m.id,
        m.sender_id,
        sender.username AS sender_username,
        m.receiver_id,
        receiver.username AS receiver_username,
        m.message_type,
        LEFT(m.message, 100) AS message_preview,
        m.timestamp
    FROM
        messages AS m
    JOIN users AS sender ON m.sender_id = sender.id
    JOIN users AS receiver ON m.receiver_id = receiver.id;
    """,
]

SQL_INDEXES = [
    "CREATE INDEX IF NOT EXISTS idx_sender_receiver_time ON messages (sender_id, receiver_id, timestamp, id);",
    "CREATE INDEX IF NOT EXISTS idx_receiver_sender_time ON messages (receiver_id, sender_id, timestamp, id);",
    "CREATE INDEX IF NOT EXISTS idx_receiver_time ON messages (receiver_id, timestamp, id);",
    "CREATE INDEX IF NOT EXISTS idx_messages_timestamp_id ON messages (timestamp, id);",
    "CREATE INDEX IF NOT EXISTS idx_user_id ON group_members (user_id, group_id);",
    "CREATE INDEX IF NOT EXISTS idx_group_time ON ugroup_messages (group_id, timestamp, id);",
    "CREATE INDEX IF NOT EXISTS idx_group_timestamp_id ON ugroup_messages (timestamp, id);",
    "CREATE INDEX IF NOT EXISTS idx_sender_group_time ON ugroup_messages (sender_id, group_id, timestamp, id);",
]

SQL_TRIGGER_FUNCTIONS = [
    """
    CREATE OR REPLACE FUNCTION trg_friendships_insert_fn()
    RETURNS TRIGGER AS $$
    BEGIN
        UPDATE users SET friends_updated_at = NOW() WHERE id = NEW.user_id;
        UPDATE users SET friends_updated_at = NOW() WHERE id = NEW.friend_id;
        RETURN NEW;
    END;
    $$ LANGUAGE plpgsql;
    """,
    """
    CREATE OR REPLACE FUNCTION trg_friendships_delete_fn()
    RETURNS TRIGGER AS $$
    BEGIN
        UPDATE users SET friends_updated_at = NOW() WHERE id = OLD.user_id;
        UPDATE users SET friends_updated_at = NOW() WHERE id = OLD.friend_id;
        RETURN OLD;
    END;
    $$ LANGUAGE plpgsql;
    """,
    """
    CREATE OR REPLACE FUNCTION trg_group_members_insert_fn()
    RETURNS TRIGGER AS $$
    BEGIN
        UPDATE users SET groups_updated_at = NOW() WHERE id = NEW.user_id;
        RETURN NEW;
    END;
    $$ LANGUAGE plpgsql;
    """,
    """
    CREATE OR REPLACE FUNCTION trg_group_members_delete_fn()
    RETURNS TRIGGER AS $$
    BEGIN
        UPDATE users SET groups_updated_at = NOW() WHERE id = OLD.user_id;
        RETURN OLD;
    END;
    $$ LANGUAGE plpgsql;
    """,
]

SQL_TRIGGERS = [
    "DROP TRIGGER IF EXISTS trg_friendships_insert ON friendships;",
    """
    CREATE TRIGGER trg_friendships_insert
    AFTER INSERT ON friendships
    FOR EACH ROW
    EXECUTE FUNCTION trg_friendships_insert_fn();
    """,
    "DROP TRIGGER IF EXISTS trg_friendships_delete ON friendships;",
    """
    CREATE TRIGGER trg_friendships_delete
    AFTER DELETE ON friendships
    FOR EACH ROW
    EXECUTE FUNCTION trg_friendships_delete_fn();
    """,
    "DROP TRIGGER IF EXISTS trg_group_members_insert ON group_members;",
    """
    CREATE TRIGGER trg_group_members_insert
    AFTER INSERT ON group_members
    FOR EACH ROW
    EXECUTE FUNCTION trg_group_members_insert_fn();
    """,
    "DROP TRIGGER IF EXISTS trg_group_members_delete ON group_members;",
    """
    CREATE TRIGGER trg_group_members_delete
    AFTER DELETE ON group_members
    FOR EACH ROW
    EXECUTE FUNCTION trg_group_members_delete_fn();
    """,
]


def connect_db():
    return psycopg.connect(
        host=db_config["host"],
        user=db_config["user"],
        password=db_config["password"],
        dbname=db_config["database"],
        port=db_config["port"],
        autocommit=False,
    )


def create_tables():
    connection = None
    try:
        connection = connect_db()
        print("成功连接到数据库")
        with connection.cursor() as cursor:
            for q in SQL_CREATE_TYPES:
                cursor.execute(q)
                print(f"执行成功：{q.strip().splitlines()[0]}")

            for q in SQL_CREATE_TABLES:
                cursor.execute(q)
                print(f"执行成功：{q.strip().splitlines()[0]}")

            for q in SQL_INDEXES:
                cursor.execute(q)
                print(f"执行成功：{q.strip()}")

            cursor.execute("ALTER SEQUENCE IF EXISTS users_id_seq RESTART WITH 10000000;")
            cursor.execute("ALTER SEQUENCE IF EXISTS ugroups_id_seq RESTART WITH 10000000;")
            print("执行成功：序列起始值已设置")

            for q in SQL_TRIGGER_FUNCTIONS:
                cursor.execute(q)
                print(f"执行成功：{q.strip().splitlines()[0]}")

            for q in SQL_TRIGGERS:
                cursor.execute(q)
                print(f"执行成功：{q.strip().splitlines()[0]}")

            connection.commit()
        print("所有表、索引与触发器已创建/更新完成")
    except Exception as e:
        print("发生错误：", e)
        if connection is not None:
            try:
                connection.rollback()
            except Exception:
                pass
        raise
    finally:
        if connection is not None:
            connection.close()


if __name__ == "__main__":
    create_tables()
