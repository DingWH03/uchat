# Uchat 管理面板模块

`admin/` 是独立的 Web 管理面板前端模块，不依赖 Node 构建链或外部 CDN：仅包含原生 HTML/CSS/JS，由 `bin/server` 在编译时内嵌并通过 `/admin/` 提供访问。

## 访问方式

1. 启动服务端（`uchat-server`）。
2. 浏览器访问 `http://<server>:<port>/admin/`（例如本地 `http://127.0.0.1:25597/admin/`）。
3. 使用管理员账号登录（角色需为 `Admin`）。普通用户登录会停留在登录页并提示权限不足。

## 功能

- **概览**：总用户数、在线用户数、活跃会话数；在线用户/会话列表；移除指定会话（展示仅显示会话序号，原始 session 仅在内存映射中用于管理 API 操作）。
- **用户管理**：用户列表与本地筛选、用户详情、好友关系查看与删除、角色切换（管理员/普通用户）、删除用户。
- **聊天记录**：查看全部近期私聊消息或按用户筛选、查看消息详情、删除消息。

面板通过同源 Cookie 调用 `/auth/*` 与 `/manager/*` 受保护接口；所有写操作需要管理员会话（服务端返回 401/403 时面板会回到登录页或提示错误）。

## 开发与安全说明

- 静态资源文件：`index.html`、`style.css`、`app.js`；由 `bin/server/src/admin_panel.rs` 使用 `include_str!` 内嵌。
- 修改前端文件后需要重新编译 `uchat-server` 才能生效；不需要额外前端构建步骤。
- 面板不加载任何外部脚本/字体/CSS；API 返回文本在写入 DOM 前经过 HTML 转义。
- 当前未实现针对管理 API 的 CSRF 令牌，依赖同源 `SameSite=Lax` Cookie 与生产环境 HTTPS/反向代理边界；上线前应同步完善服务端 CSRF/安全头与鉴权策略（见 `docs/iteration-plan.md`）。
- 旧的只读概览仍保留在 `GET /manager`（兼容 `/manager/`），并链接到本面板。
