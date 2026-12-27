# ADR-0002: 统一 WebSocket 协议并引入版本/大小约束

- 状态：Accepted（维护者 2026-12-27 拍板选择方案 A；实现进度跟踪 `ISSUE-001`；协议版本已在事件载荷扩展后升级为 v2）
- 日期：2026-12-27
- 相关文档/代码：`crate/uchat_model/src/{frame.rs,message.rs,event/content/public.rs}`、`bin/server/src/api/handler/ws/mod.rs`、`bin/server/src/api/request/{message.rs,utils.rs}`、`lib/uchat_client/src/ws/{mod.rs,handler.rs}`、`docs/iteration-plan.md` 的 `ISSUE-001`/`ISSUE-004`/`ISSUE-006`

## 背景

当前协议层同时存在两套表示：

- REST 使用 JSON（`serde_json`），WebSocket 服务端也把 `ClientMessage`/`ServerMessage` 序列化为 JSON Text；事件 `PublicEvent` 同样以 JSON Text 广播。
- `crate/uchat_model` 又定义了带魔数/版本/方向/长度头的二进制帧 `FrameCodec`，客户端已经改为一律发送与接收二进制帧。

实际结果是：客户端发 Binary 被服务端忽略；服务端发 Text 被客户端忽略；私聊/群聊消息与在线事件全部无法送达（`ISSUE-001`）。同时现有二进制解码对长度字段缺少上限校验（`read_u32` 后直接分配缓冲区），存在内存耗尽风险；协议没有版本协商与错误回执。

## 决策

1. **WebSocket 数据通道统一采用 `uchat_model::frame` 二进制帧协议**，REST 继续使用 JSON；不再混用 Text/Binary 表示业务消息。
2. 帧协议携带 `version`（已有字段，当前 `VERSION=2`：v2 增加 `PublicEvent.actor_user_id` 与媒体消息帧）；当前实现以固定版本号严格校验并拒绝不兼容帧，显式能力协商与错误回执仍待后续补充。
3. 为所有消息/事件结构增加解码上限：单帧最大长度（例如文本消息限制在合理字节数，头像走 HTTP 上传）、字段长度上限、UTF-8 校验；超限返回错误而不是 panic/无界分配；拒绝方向错误、多余尾随字节、非法 kind。
4. 服务端与客户端共享 `FrameCodec` 编解码与单元测试，服务端对 Binary 帧统一处理 `ClientMessage`，对 Text 只保留明确拒绝/调试日志；服务端到客户端消息与事件统一通过 `ServerMessage::to_frame()` 发送（或按第 5 节备选统一 JSON）。
5. 补充消息发送回执/错误语义（至少成功广播与失败可观测），客户端处理 WS 关闭/重连；协议细节变更新增 ADR 修订。

## 备选方案

| 方案 | 优点 | 缺点/风险 |
|------|------|-----------|
| A. 统一二进制帧（已选） | 已有模型/编解码代码与方向/版本头；带宽更小；可扩展 flags | 需要补齐长度上限、版本协商与调试工具；JSON 调试便利性下降（可提供调试解码工具） |
| B. 统一 JSON Text | 实现快、调试直观，服务端当前代码已接近此方案 | 模型里已有二进制 FrameCodec 将长期闲置或删除；文本解析开销与字段扩展/边界校验仍需专门处理；若删除二进制需迁移文档与代码 |
| C. 双协议（按协商选择） | 兼容旧客户端/调试期便利 | 双倍协议维护与测试矩阵，早期项目复杂度不值得；除非明确需要兼容存量客户端 |

## 后果

### 正面

- 实时消息、群聊与事件链路可按统一契约实现与测试，避免双向静默丢包。
- 解码边界安全可控，后续扩展（ACK、已读、输入状态等）有明确帧类型空间。

### 代价/风险

- 需要同时修改共享模型、服务端 WS 处理、客户端 WS 处理与事件广播，并更新测试/ADR。
- 二进制协议调试需要工具或日志辅助。

### 缓解

- 先在 `uchat_model` 写编解码与边界单元测试，再改服务端/客户端；用本地 mock/in-memory 通道做协议测试，不依赖数据库即可验证帧层。
- 保留 `serde` JSON 用于 REST，避免扩大改动面。

## 验证

- `uchat_model`：`ClientMessage`/`ServerMessage`/`PublicEvent` 往返编解码；非法长度/截断/超限/错误方向/尾随数据/非法 UTF-8 错误用例。
- 服务端：不依赖 DB 的 WS 协议处理测试（或最小 fake 服务）验证 Binary 接收与响应、Text 拒绝、关闭连接清理。
- 客户端：handler 处理消息/事件并写入 SQLite/广播事件测试（使用临时目录，不依赖真实网络/数据库）。
- 集成（待数据库/Redis 就绪）：真实 WebSocket 私聊/群聊收发、发送方回显、好友在线事件端到端。
