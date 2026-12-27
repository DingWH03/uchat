# ADR-0003: 独立 Rust 管理面板服务与内部管理 API 监听

- 状态：Accepted
- 日期：2026-12-27
- 相关文档/代码：`bin/admin/`、`bin/server/src/server/route/mod.rs`、`bin/server/src/server/mod.rs`、`bin/server/src/config/model.rs`、`admin/`、`admin/README.md`

## 背景

管理面板最初由 `bin/server` 在同一监听地址上直接提供 `/admin/` 静态资源，并在公网监听器上暴露 `/manager/**` 管理 API。存在以下问题：

- 管理面与客户端公网 API 共用进程、端口与暴露面，无法独立启停/发布；
- `/manager/**` 与 `/admin/` 对公网可达（仅依赖 Cookie 鉴权）；
- 管理面板与主服务紧耦合，后续独立部署/内网隔离需要改主服务；
- 缺少统一的 CSRF/Origin 校验、安全响应头与代理后真实客户端 IP 处理。

## 决策

采用**独立 Rust 管理服务 + 主服务内部管理监听器 + 同源 API 代理**：

1. 主服务 `uchat-server` 拆分两个监听路由：
   - 公网监听（`[server].address`，默认 25597）：仅挂载 `/auth`、`/user`、`/friend`、`/group`、`/message` 与健康/入口接口，不再挂载 `/manager/**` 与 `/admin/**`；
   - 内部管理监听（`[admin].address`，默认 `127.0.0.1:25598`，可 `enabled = false` 关闭）：挂载管理 API `/manager/**` 与管理所需 `/auth/*`，并信任内部代理写入的 `X-Forwarded-For` 以还原客户端 IP。
2. 新增独立 workspace 成员 `bin/admin`（二进制 `uchat-admin`）：
   - 负责提供 `admin/` 静态面板（`/admin/`、`/admin/app.js`、`/admin/style.css`）；
   - 作为同源反向代理，将 `/auth/login`、`/auth/logout`、`/auth/check_session` 与 `/manager/**` 转发到主服务内部管理监听器；
   - 仅允许白名单路径；对状态变更方法（POST/DELETE 等）校验 `Origin`/`Referer` 与请求 `Host` 同源；
   - 为所有响应补充 CSP、`X-Content-Type-Options`、`X-Frame-Options`、`Referrer-Policy` 安全头；
   - 代理时将客户端 `X-Forwarded-For` 覆盖为连接对端地址，避免客户端伪造。
   - 默认监听 `127.0.0.1:25600`（环境变量 `UCHAT_ADMIN_LISTEN`），上游默认 `http://127.0.0.1:25598`（`UCHAT_ADMIN_UPSTREAM`）。
3. 浏览器只访问管理服务源，现有静态面板仍使用相对路径 `/auth/*`、`/manager/*`，无需跨域/CORS；Cookie 与 `Set-Cookie` 经代理透传。
4. 管理 API 仍由主服务校验管理员 session；管理服务不直接访问数据库/Redis/S3，避免业务逻辑分裂。
5. 默认部署边界：管理服务与主服务内部管理监听器仅部署在内网/回环/VPN/反向代理后，不映射公网端口；HTTPS 在边界反向代理终止。

## 后果

### 正面

- 公网 API 端口不再暴露管理面板与管理路由，减少攻击面；
- 管理面板可独立启停、发布与扩展，主服务故障/升级不与管理 UI 互相牵连；
- 继续保持 Rust 单栈、无 Node 构建链；管理前端仍为独立静态模块；
- 同源代理保留浏览器 Cookie 语义，避免跨域 CORS/SameSite 复杂度；
- 管理服务统一处理 Origin/CSRF 校验与安全头，真实客户端 IP 通过受控代理链传递。

### 代价/风险

- 运维多一个服务/端口与配置（`UCHAT_ADMIN_LISTEN`、`UCHAT_ADMIN_UPSTREAM`、`[admin]`）；
- 代理需处理 Cookie/Set-Cookie、hop-by-hop 头、超时与 502 错误；管理 API 请求体上限 2 MiB；
- 管理服务若置于其他反向代理之后，需确保 `X-Forwarded-For` 的第一个地址为受信来源；当前实现信任连接对端写入的 XFF，后续如多级代理需扩展 trusted proxy 配置；
- 原生静态面板仍需后续补充自动化浏览器/E2E 测试；管理 API 统一鉴权中间件仍可继续抽离。

### 缓解

- 默认监听绑定回环地址；`[admin].enabled=false` 可完全关闭内部管理监听；
- 管理服务代理路径白名单 + 同源 Origin/Referer 校验 + 安全响应头；
- 主服务仅管理监听器启用 XFF 解析，公网监听器仍使用 TCP 对端地址作为客户端 IP。

## 备选方案

| 方案 | 放弃原因 |
|------|----------|
| 面板继续内嵌主服务同端口 | 公网端口暴露管理面，无法独立部署；仅适合 MVP |
| 浏览器跨域直连主服务 `/manager` | CORS/Cookie/SameSite/跨域 CSRF 复杂，且管理 API 仍需公网暴露 |
| 管理服务直接连接数据库/Redis | 绕过业务校验/权限/审计，模型与逻辑漂移，凭据扩散 |
| 立即改为 Rust SSR 面板 | 现有静态面板功能足够；SSR 不是隔离目标必需项，成本收益不匹配 |

## 验证

- 单元测试：`bin/admin` 路径白名单/同源校验/安全头/内嵌资源测试；主服务配置解析测试。
- 本地实测：
  - 公网端口 `/manager`、`/manager/`、`/admin/` 不可访问（404）；
  - 内部管理端口匿名访问 `/manager` 为 401；
  - 通过 `uchat-admin` 登录（带同源 Origin）成功下发 Cookie，`/auth/check_session` 返回 `Admin`，管理 API 经代理正常工作；
  - 无 Origin/跨源 Origin 的写请求被 403 拒绝；安全响应头存在；
  - 原有 `live_e2e` 对公网 API/WS 流程通过。
- 待补：将管理面板代理与安全头验证纳入自动化集成测试；多级反向代理场景的受信代理配置。
