# Lemma 架构

[English](architecture.md) | 中文

修改 `crates/` 下的任何内容之前先读本文。术语以[术语表](glossary/README.zh.md)为准；单个 crate 的契约（含 turn 多步循环、中止与续传、工具路径限制、Web 回退顺序及预定义 provider 格式粘性）写在对应 crate 的 `//!` 与 `///` 文档注释中。

## Crate 分层

| 层 | Crate | 职责 |
| --- | --- | --- |
| 契约 | `lemma-proto`、`lemma-core`、`lemma-model` | 传输层绑定与错误码辅助；规范消息追踪类型；与厂商无关的模型接口 |
| 领域 | `lemma-db`、`lemma-session`、`lemma-provider`、`lemma-crypto` | SQLite 初始化与迁移；会话消息树；provider 与模型目录；API key 加密 |
| 执行 | `lemma-adapter`、`lemma-tool` | 厂商线上格式与 Web 后端；文件、shell 与 Web 工具执行 |
| Agent | `lemma-agent` | Turn 生命周期（`start`、`resume`、`abort`）、多步工具循环与会话工具装配 |
| RPC | `lemma-rpc` | 组装到同一路由上的 ConnectRPC 服务处理器 |
| 引擎 | `lemma-engine` | 基于数据目录的引擎装配与进程内传输 |
| 宿主 | `lemma-daemon`、`lemma-napi`、`lemma-uniffi` | 守护进程二进制、Electron Node-API addon 与 Android UniFFI 门面 |

[`architecture-rules.ts`](../scripts/repo-check/architecture-rules.ts) 强制单向层依赖、将 SQL 表访问限定在 `lemma-session` 与 `lemma-provider` 内，并保证 `crates/shared/` 可跨全部宿主构建（[crates/AGENTS.md](../crates/AGENTS.md)）。

## 运行时

| 运行时 | 宿主 | 存储 | 工具 |
| --- | --- | --- | --- |
| 守护进程 | `lemma-daemon`（默认监听 `127.0.0.1:1025`，托管内嵌 `web/dist`） | `<LEMMA_DATA_DIR>/lemma.db` 的 SQLite | 绑定目录或每会话独立工作区 |
| 桌面端 | Electron utility process 中的 `lemma-napi`（[desktop/AGENTS.md](../desktop/AGENTS.md)） | `<userData>/lemma.db` 的 SQLite | 绑定目录或每会话独立工作区 |
| Android | 经 OkHttp 进程内调用的 `lemma-uniffi`（[mobile/AGENTS.md](../mobile/AGENTS.md)） | `<filesDir>/lemma.db` 的 SQLite | 每会话独立工作区 |

三种宿主共用同一套数据目录布局：`lemma.db`（WAL 模式并开启外键的 SQLite）、`secrets.json`（首次启动时生成，存放用于 AES-256-GCM 加密的 `secret_key`）与 `workspaces/`（备份时须同时保留 `lemma.db` 与 `secrets.json`）。

## 传输层契约

- **传输契约与错误分类**：`proto/lemma/v1`（[proto/AGENTS.md](../proto/AGENTS.md)）对可本地化业务错误通过 `ErrorInfo` 附加封闭枚举 `ErrorReason`（`errors.proto`）；基础设施故障返回不带错误原因、附原始英文信息的内部 Connect 错误。
- **流打开前与流打开后的 turn 错误**：`AgentService.SendMessage` 在流打开前将校验与准备失败作为 RPC 错误返回且不写入消息；流打开后的中途失败以终止性 `error` 流事件送出，并将失败 step 的助手占位消息落定为 `error` 状态。
- **传输通道**：ConnectRPC 处理器当前在 `lemma-daemon` 中通过本地回环 HTTP、在 `lemma-napi` 与 `lemma-uniffi` 中通过 `InProcessTransport` 提供无鉴权传输。

## 持久化

- **只增不改的消息树**：`lemma_db::open` 自动执行 SQLite 迁移；分支在 `Root` 或更早的 turn 边界下追加节点而不改写历史，模型请求只折叠从根到叶子的上下文路径（省略兄弟分支及中断 turn 中未获回应的工具调用）。
- **解耦的 provider 引用**：`messages.provider_id` 不设外键，删除 provider 不会破坏历史会话与消息。
- **预定义补齐与密钥加密**：查询 provider 或 Web provider 列表时自动补齐缺失的预定义行，`ProviderService` 使用由 `secrets.json` 中 `secret_key` 派生的密钥对所有非空 API key 做 AES-256-GCM 加密。
