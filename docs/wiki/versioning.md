# 版本管理与兼容性策略

本文定义 Uchat 的发布版本、协议版本、数据库 schema 版本、最低客户端版本以及旧 Release 清理规则。策略自 v1.0.5 之后生效；实现与 CI 校验入口见 `tools/check_version.py`、`tools/version_info.py`、`tools/prune_releases.py`。

## 1. 版本维度

Uchat 处于快速迭代期，**不维护服务端与客户端两套独立 SemVer**；采用“统一发布版本 + 独立协议/Schema/最低客户端”的四维版本模型：

| 维度 | 来源 | 示例 | 变更规则 |
|------|------|------|----------|
| 发布版本 Release Version | 根 `VERSION`（同步到 Cargo workspace、Flutter `pubspec.yaml`、Windows 安装器、`CHANGELOG.md`） | `1.1.0` | `MAJOR.MINOR.PATCH`；服务端、管理服务、Flutter 客户端与所有安装包共用同一发布版本 |
| 协议版本 Protocol Version | `crate/uchat_model/src/frame.rs` 的 `VERSION`（并通过 `uchat_model::frame::VERSION` 暴露） | `v5` | WebSocket 二进制帧/握手协议出现不兼容变更时 +1，与发布版本无关 |
| 数据库 Schema 版本 | `bin/server/src/db/migrations.rs` 的 `POSTGRES_MIGRATIONS` 最大版本 | `v13` | 每次新增 PostgreSQL 迁移 +1；启动自动迁移，只向前迁移 |
| 最低客户端版本 | `config.toml.example` 的 `min_client_version`（运行时可由 `config.toml` 覆盖） | `1.0.5` | 低于该版本的客户端被服务端拒绝；默认等于发布版本，向后兼容时可保持较低值 |
| 客户端构建号 | Flutter `pubspec.yaml` 的 `+build` | `1.1.0+5` | 仅用于应用安装包升级判断，不参与兼容性判断 |

`tools/check_version.py` 在 CI 强制校验：`VERSION`、所有 Cargo 包、Flutter 版本、`CHANGELOG` 发布说明与 Release tag 一致，且 `min_client_version` 格式合法、不得高于当前发布版本。`tools/version_info.py` 汇总并校验各来源（支持 `--json`/`--markdown`）。

## 2. 兼容性与强制升级

### 2.1 客户端请求头

所有客户端 HTTP 请求与 WebSocket 握手必须携带：

```http
X-Uchat-Client-Version: 1.1.0
X-Uchat-Protocol-Version: 5
User-Agent: Uchat/1.1.0 (linux)
```

- `uchat_model::version::RELEASE_VERSION` = 发布版本（`CARGO_PKG_VERSION`）。
- 协议版本 = `uchat_model::frame::VERSION`。
- 缺少版本头、协议不匹配或客户端版本低于 `min_client_version` 时，服务端返回 HTTP `426 Upgrade Required`，响应体为：

```json
{
  "status": false,
  "code": 426,
  "message": "客户端版本 x 低于最低支持版本 y，请升级客户端",
  "data": {
    "server_version": "1.1.0",
    "protocol_version": 5,
    "min_protocol_version": 5,
    "min_client_version": "1.0.5",
    "db_schema_version": 13,
    "upgrade_url": "https://github.com/DingWH03/uchat/releases/latest"
  }
}
```

- `/healthz`、`/readyz`、`/meta/version`、`/files/*` 以及 Swagger/OpenAPI 文档路径不要求版本头，保证探针与升级前探测可用。
- 以下路径强制校验：`/auth/**`（含 `/auth/ws`）、`/friend/**`、`/group/**`、`/message/**`、`/push/**`、`/user/**`。
- 管理服务 `uchat-admin` 的内部 `/auth` 代理面向浏览器管理面板，不受客户端版本头限制；内部管理 API `/manager/**` 仅监听内部网络。

### 2.2 公开版本元数据

- `GET /meta/version` 返回 `VersionInfo`（不要求版本头）。
- `GET /healthz` 在原有 `status/version` 基础上附带 `protocol_version`、`min_protocol_version`、`min_client_version`、`db_schema_version`、`upgrade_url`。
- 客户端启动时先调用 `/meta/version` 检查服务端协议与最低客户端版本；不兼容时 Rust 客户端返回包含最低版本与升级地址的错误，Flutter 登录页显示不可忽略的版本不兼容提示与复制/重试操作并禁用登录注册，直到用户升级客户端或切换服务器。
- HTTP 426 响应在客户端统一转换为带升级地址的可读错误；WebSocket 握手在协议/版本不匹配时直接返回 426，不再进入升级。

### 2.3 数据库版本

- 服务启动自动执行迁移到当前二进制支持的最新 schema；`_uchat_migrations` 记录历史。
- 服务端升级前必须备份；schema 只向前迁移，镜像回滚不自动回滚数据库，回滚服务端必须恢复升级前备份。
- `/meta/version` 暴露 `db_schema_version` 便于运维确认迁移是否完成。

### 2.4 REST API 破坏性变更

- 当前客户端与服务端同发布节奏，REST 破坏性变更仍通过提升协议版本或提升 `min_client_version` 强制升级客户端；不得静默改变已有 JSON 字段语义。
- 后续若出现独立第三方 API 消费方，再引入显式 `/api/v2` 或 `X-Uchat-API-Version` 头，不与当前客户端协议混用。

## 3. 当前兼容矩阵

| 发布版本 | 协议版本 | 数据库 Schema | 最低客户端版本 | 支持说明 |
|----------|----------|---------------|----------------|----------|
| 1.1.0 | v5 | v13 | 1.0.5 | 当前稳定版；新增客户端交互重构、好友申请历史与群资料预览；向后兼容 1.0.5 客户端 |
| 1.0.5 | v5 | v12 | 1.0.5 | 上一稳定版；协议与客户端校验兼容 |

> 每次发布的兼容矩阵由 `python3 tools/version_info.py --markdown` 生成并写入 Release Notes（发布工作流自动追加）；手工发布时也必须确认。

## 4. 旧 Release 清理策略

由于 API/协议高频变化且旧客户端无法保证兼容，**GitHub Releases 只保留最新稳定版**：

- 发布新版本并验证稳定后，运行清理脚本：

```bash
# 先演练
python3 tools/prune_releases.py --keep 1
# 确认后执行（删除旧 Release 及附件，保留 git tag 与 CHANGELOG）
python3 tools/prune_releases.py --keep 1 --apply
```

- 清理范围：GitHub Release 页面与其构建资产；**保留 git tag** 作为源码审计记录。
- README、Wiki 页面与 Release 说明必须提示：“仅支持最新 Release；旧版客户端会被服务端 426 拒绝，请升级”。
- 当前已按策略清理 v1.0.0、v1.0.2、v1.0.3、v1.0.4、v1.0.5 的 Release，仅保留 v1.1.0（git tag 保留）。
- 若未来需要支持企业私有分发或离线归档，可自行将历史 Release 资产转移到内网归档，不要继续留在公开下载页。

## 5. 发布检查清单

1. 更新 `VERSION`、Cargo workspace 版本、Flutter `pubspec.yaml` 版本、`CHANGELOG.md`；
2. 只在存在不兼容协议变化时提升 `frame.rs::VERSION`，并同步更新 `config.toml.example` 的 `min_client_version`；
3. 运行 `python3 tools/check_version.py` 与 `python3 tools/version_info.py --markdown`；
4. 本地验证：
   - 无版本头/旧版本/旧协议请求返回 426 且含升级地址；
   - 新客户端可正常注册/登录/WS/媒体直传；
   - `live_e2e`、Rust/Flutter 测试通过；
5. 打 tag 触发 Release 工作流，确认 Release Notes 包含兼容矩阵；
6. 发布转正式后执行 `tools/prune_releases.py --keep 1 --apply`，更新部署 Wiki 兼容矩阵并通知用户升级客户端。
