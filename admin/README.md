# Uchat 管理面板模块

`admin/` 是独立的 Web 管理面板前端模块，不依赖 Node 构建链或外部 CDN：仅包含原生 HTML/CSS/JS，由独立的 Rust 服务 `bin/admin`（二进制 `uchat-admin`）在编译时内嵌并提供访问。

架构决策与安全边界见 [docs/adr/0003-admin-panel-service.md](../docs/adr/0003-admin-panel-service.md)。

## 访问方式

1. 启动主服务 `uchat-server`（配置中启用 `[admin]` 内部管理监听，默认 `127.0.0.1:25598`）。
2. 启动独立管理服务 `uchat-admin`（默认监听 `127.0.0.1:25600`，上游为 `http://127.0.0.1:25598`）：
   ```bash
   # 默认值即可本地运行
   UCHAT_ADMIN_LISTEN=127.0.0.1:25600 \
   UCHAT_ADMIN_UPSTREAM=http://127.0.0.1:25598 \
   cargo run -p uchat-admin
   ```
3. 浏览器访问 `http://127.0.0.1:25600/admin/`（根路径 `/` 会跳转到 `/admin/`）。
4. 使用管理员账号登录（角色需为 `Admin`）。普通用户登录会停留在登录页并提示权限不足。

## 功能

- **概览**：总用户数、在线用户数、活跃会话数；在线用户/会话列表；移除指定会话（展示仅显示会话序号，原始 session 仅在内存映射中用于管理 API 操作）。
- **用户管理**：用户列表与本地筛选、用户详情、好友关系查看与删除、角色切换（管理员/普通用户）、删除用户。
- **聊天记录**：查看全部近期私聊消息（可按用户筛选）与全部近期群聊消息，查看详情或删除。管理 API 路由由统一管理员鉴权中间件保护并写入 `target=audit` 审计日志。

面板通过同源 Cookie 调用经过 `uchat-admin` 代理的 `/auth/*` 与 `/manager/*` 接口；所有写操作需要管理员会话（服务端返回 401/403 时面板会回到登录页或提示错误）。

## 模块边界与安全约束

- 静态资源文件：`index.html`、`style.css`、`app.js`；由 `bin/admin/src/main.rs` 使用 `include_str!` 内嵌。
- 修改前端文件后需要重新编译 `uchat-admin` 才能生效；不需要额外前端构建步骤。
- `uchat-admin` 只代理白名单路径：`/auth/login`、`/auth/logout`、`/auth/check_session`、`/manager` 与 `/manager/**`。
- 对 POST/DELETE 等状态变更请求校验 `Origin`/`Referer` 与 `Host` 同源；所有响应附加 CSP、`X-Content-Type-Options`、`X-Frame-Options`、`Referrer-Policy` 安全头。
- 默认情况下代理会把客户端 `X-Forwarded-For` 覆盖为连接对端地址，不信任客户端自带 XFF；主服务仅在其**内部管理监听器**上信任该头以还原客户端 IP 用于登录限速/会话记录。请勿把内部管理端口或管理服务暴露到公网。
- 多级反向代理部署时，可配置 `UCHAT_ADMIN_TRUSTED_PROXIES`（逗号分隔 IP/CIDR，例如 `127.0.0.1,10.0.0.0/8`）声明可信代理。仅当连接对端命中所配置 CIDR 时，管理服务才会从右向左剥离可信代理并解析真实客户端 IP；非可信对端仍直接使用对端地址，无法伪造 XFF。
- 主服务公网监听不挂载 `/admin/**` 与 `/manager/**`；管理 API 仅挂在 `[admin].address` 内部监听上，默认 `127.0.0.1:25598`。
- 面板不加载任何外部脚本/字体/CSS；API 返回文本在写入 DOM 前经过 HTML 转义，头像链接仅允许 `http/https`。
- 部署建议：管理服务与管理内部端口仅绑定内网/回环/VPN，HTTPS 由边界反向代理终止；面板与旧只读概览 `/manager` 均需管理员会话。若管理服务位于反向代理之后，代理需保留原始 `Host` 头（同源 Origin 校验依赖 `Host`），并正确覆盖 `X-Forwarded-For`。多级可信代理通过 `UCHAT_ADMIN_TRUSTED_PROXIES` 配置（见上）；`docker/Dockerfile.admin` 可用于构建管理服务镜像（环境变量同上，默认仅绑定 127.0.0.1，容器部署时按需改为内部网卡地址）。
- 自动化浏览器检查：`tools/admin_browser_e2e.mjs` 使用真实 Chrome（CDP）验证登录、概览统计、用户/私聊/群聊标签页、无外部资源请求与退出流程；运行方式见 `tools/README.md`。
