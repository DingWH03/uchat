# Tools

## 1. 初始化数据库

使用 apt 安装依赖后，在 `config.toml` 中设置 `[database]` 的 `type` 与 `url`，然后执行：

```bash
# MySQL（需要 python3-pymysql）
python3 tools/init_mysql.py

# PostgreSQL（需要 python3-psycopg）
python3 tools/init_postgresql.py
```

更新 sqlx 离线缓存：

```bash
SQLX_OFFLINE=false DATABASE_URL="postgresql://..." \
  cargo sqlx prepare --workspace -- \
    --no-default-features --features postgres,swagger,session-redis,cache-redis -p uchat-server
```
