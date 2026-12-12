# Lemma 架构

[English](architecture.md) | 中文

修改 `crates/` 下的任何内容之前先读本文。术语以[术语表](glossary/README.zh.md)为准；单个 crate 的契约（含多步骤循环、会话事件流监听、steer/follow-up 队列、工具路径限制、网页搜索与抓取回退顺序以及预置服务商补齐与重置）写在对应 crate 的 `//!` 与 `///` 文档注释中。

## Crate 分层

| 层 | Crate | 职责 |
| --- | --- | --- |
| 契约 | `lemma-proto`、`lemma-core`、`lemma-model` | 传输层绑定与错误码辅助；规范消息追踪类型；与厂商无关的模型接口 |
| 领域 | `lemma-db`、`lemma-session`、`lemma-provider`、`lemma-crypto` | SQLite 初始化与迁移；JSONL 会话日志、blob 存储与会话索引；服务商与模型目录；API 密钥加密 |
| 执行 | `lemma-adapter`、`lemma-tool` | 厂商线上格式与网页搜索与抓取后端；双通道文件、终端与网页搜索与抓取工具执行 |
| 智能体 | `lemma-agent` | 会话运行（`send_input`、`watch_session`、`abort_session`）、steer/follow-up 队列、多步骤工具循环与会话工具装配 |
| RPC | `lemma-rpc` | 组装到同一路由上的 ConnectRPC 服务处理器 |
| 引擎 | `lemma-engine` | 基于数据目录的引擎装配与进程内传输 |
| 宿主 | `lemma-daemon`、`lemma-napi`、`lemma-uniffi` | 守护进程二进制、Electron Node-API addon 与 Android UniFFI 门面 |

[`architecture-rules.ts`](../scripts/repo-check/architecture-rules.ts) 强制单向层依赖、将 SQL 表访问限定在 `lemma-session` 与 `lemma-provider` 内，并保证 `crates/shared/` 可跨全部宿主构建（[crates/AGENTS.md](../crates/AGENTS.md)）。

展示状态、UI 编排与单端特有行为留在客户端（`web/`、`desktop/`、`mobile/`）；仅三端共享的领域状态、持久化、传输契约以及模型与工具执行逻辑放入 `crates/shared/`。

## 运行时

| 运行时 | 宿主 | 存储 | 工具 |
| --- | --- | --- | --- |
| 守护进程 | `lemma-daemon`（默认监听 `127.0.0.1:1025`，托管内嵌 `web/dist`） | `<LEMMA_DATA_DIR>/`（`sessions/`、`blobs/`、`lemma.db`） | 绑定目录或每会话独立工作区 |
| 桌面端 | Electron utility process 中的 `lemma-napi`（[desktop/AGENTS.md](../desktop/AGENTS.md)） | `<userData>/`（`sessions/`、`blobs/`、`lemma.db`） | 绑定目录或每会话独立工作区 |
| Android | 经 OkHttp 进程内调用的 `lemma-uniffi`（[mobile/AGENTS.md](../mobile/AGENTS.md)） | `<filesDir>/`（`sessions/`、`blobs/`、`lemma.db`） | 每会话独立工作区 |

三种宿主共用同一套数据目录布局：`sessions/`（只增不改的 `.jsonl` 会话日志）、`blobs/`（SHA-256 内容寻址二进制存储）、`lemma.db`（WAL 模式并开启外键的 SQLite，存放服务商与可重建的 `session_index`）、`secrets.json`（首次启动时生成，存放用于 AES-256-GCM 加密的 `secret_key`）与 `workspaces/`（备份时须同时保留 `sessions/`、`blobs/`、`lemma.db` 与 `secrets.json`）。

## 传输层契约

- **传输契约与错误分类**：`proto/lemma/v1`（[proto/AGENTS.md](../proto/AGENTS.md)）对可本地化业务错误通过 `ErrorInfo` 附加封闭枚举 `ErrorReason`（`errors.proto`）；基础设施故障返回不带错误原因、附原始英文信息的内部 Connect 错误。
- **会话输入与事件流**：`AgentService.SendInput` 同步校验请求并启动会话运行或排入 `steer` / `follow-up` 输入；`AgentService.WatchSession` 重放并实时推送带序号的 `SessionEvent`（含按块索引的增量与实时工具输出），直至会话排空回到空闲，中途失败以终止性 `turn_error` 事件送出。
- **传输通道**：ConnectRPC 处理器当前在 `lemma-daemon` 中通过本地回环 HTTP、在 `lemma-napi` 与 `lemma-uniffi` 中通过 `InProcessTransport` 提供无鉴权传输；`lemma-daemon` 只响应主机为 `localhost`、`.localhost` 子域名或回环 IP 地址的请求，因此重新解析到回环地址的 DNS 域名无法访问它。

## 持久化

- **只增不改的 JSONL 会话树与可重建索引**：`lemma-session` 将每个会话持久化为只增不改的 `sessions/<session id>.jsonl` 日志（仅写入已落定的消息与元数据，不写流式占位数据），并在启动时重建 `lemma.db` 中的 `session_index`；分支在 `Root` 或更早一轮边界下追加节点而不改写历史，模型请求只折叠从根到叶子的上下文路径，省略兄弟分支、未获回应的工具调用以及仅面向 UI 的工具 `details`。
- **解耦的服务商引用**：消息条目记录 `provider_id` 而不设外键，删除服务商不会破坏历史会话与消息。
- **预置补齐与密钥加密**：查询服务商或网页搜索与抓取服务商列表时自动补齐缺失的预置行，`ProviderService` 使用由 `secrets.json` 中 `secret_key` 派生的密钥对所有非空 API 密钥做 AES-256-GCM 加密。
