# Tools

## 1. 初始化数据库

使用 Python 3.11+（或安装 `tomli`）在仓库根目录执行，配置读取 `CONFIG_PATH`（默认 `config.toml`）：

```bash
# PostgreSQL（需要 psycopg）
python3 tools/init_postgresql.py

# MySQL（需要 python3-pymysql）
python3 tools/init_mysql.py
```

`config.toml` 的 `[database]` 需同时设置 `type` 与 `url`，且 `type` 与服务端编译 feature/启动配置一致。当前脚本直接建表/索引/视图/触发器，没有版本化迁移表（计划见 `docs/iteration-plan.md` 的 `ISSUE-010`）。

## 2. 更新 SQLx 离线缓存

`.sqlx/` 当前只包含 PostgreSQL 查询缓存；修改 SQL 查询后需在可连接 PostgreSQL 的环境执行：

```bash
SQLX_OFFLINE=false DATABASE_URL="postgresql://..." \
  cargo sqlx prepare --workspace -- \
    --no-default-features --features postgres,swagger,session-redis,cache-redis -p uchat-server
```

离线检查：

```bash
SQLX_OFFLINE=true cargo check --workspace --all-targets \
  --no-default-features --features postgres,session-redis,cache-redis
```

MySQL feature 的离线构建/缓存策略尚未确定（`ISSUE-010`）。

## 3. OpenAPI 转 Markdown

仓库根目录执行：

```bash
python3 tools/apidoc2md.py
```

脚本读取 `docs/api/openapi.json` 并生成 `docs/api/openapi.md`。预生成 JSON 应在接口变更后同步更新（当前未自动化，见 `ISSUE-011`）。
