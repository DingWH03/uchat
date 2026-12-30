# Tools

## 1. 初始化数据库

使用 Python 3.11+（或安装 `tomli`）在仓库根目录执行，配置读取 `CONFIG_PATH`（默认 `config.toml`）：

```bash
# PostgreSQL（需要 psycopg）
python3 tools/init_postgresql.py

# MySQL（需要 python3-pymysql）
python3 tools/init_mysql.py
```

`config.toml` 的 `[database]` 需同时设置 `type` 与 `url`，且 `type` 与服务端编译 feature/启动配置一致。

服务端启动时会自动执行 `bin/server/migrations/{postgres,mysql}` 的版本化迁移并记录到 `_uchat_migrations`（空库自动建表、旧库自动升级）。上述 Python 脚本读取并执行同一批迁移文件、同样按 `_uchat_migrations` 跳过已应用版本，仅用于不启动服务时的手工初始化/升级，不再维护独立 DDL。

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

MySQL 侧查询已全部改为运行时 `sqlx::query*`，无需 MySQL 离线缓存；离线验证：

```bash
SQLX_OFFLINE=true cargo check -p uchat-server --no-default-features \
  --features mysql,session-redis,cache-redis
```

MySQL 迁移已在真实 MySQL 8.4 实例验证（迁移 v1~v7、API 与 `live_e2e` 全链路通过）。

## 3. 版本一致性检查

```bash
python3 tools/check_version.py
```

校验根 `VERSION` 与各 Cargo package、Flutter `pubspec.yaml` 版本一致。

## 4. OpenAPI 同步

服务端支持无需 swagger feature 导出 OpenAPI JSON：

```bash
# 在仓库根目录执行（不需要连接数据库/Redis/MinIO）
cargo run -p uchat-server --no-default-features --features postgres -- --print-openapi \
  > docs/api/openapi.json
python3 tools/apidoc2md.py
```

`tools/apidoc2md.py` 读取 `docs/api/openapi.json` 并生成 `docs/api/openapi.md`。新增 REST handler 时同步补充 `#[utoipa::path]` 与 `api/doc.rs` 注册。

## 5. 管理面板浏览器 E2E

`tools/admin_browser_e2e.mjs` 使用 Node 内置 WebSocket/fetch 与 Chrome DevTools Protocol，不依赖 npm 包。需先启动主服务与 `uchat-admin`，并准备管理员测试账号：

```bash
UCHAT_ADMIN_URL=http://127.0.0.1:25600/admin/ \
UCHAT_E2E_ADMIN_ID=<管理员ID> \
UCHAT_E2E_ADMIN_PASSWORD=<管理员密码> \
node tools/admin_browser_e2e.mjs
```

脚本会校验登录、概览统计、用户/私聊/群聊标签页、无外部资源请求以及退出登录。多级代理可信配置使用 `uchat-admin` 的 `UCHAT_ADMIN_TRUSTED_PROXIES`（IP/CIDR，逗号分隔）。
