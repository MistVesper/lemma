# Lemma 架构

[English](architecture.md) | 中文

修改 `crates/` 下的任何内容之前先读本文。术语以[术语表](glossary/README.zh.md)为准；单个 crate 的契约（含多步骤循环、会话事件流监听、steer/follow-up 队列、工具路径限制、网页搜索与抓取回退顺序以及预置服务商补齐与重置）写在对应 crate 的 `//!` 与 `///` 文档注释中。

## Crate 分层

| 层 | Crate | 职责 |
| --- | --- | --- |
| 契约 | `lemma-proto`、`lemma-core` | 由 `proto/` 生成的 Protobuf 消息类型（不含 RPC 运行时）；规范消息追踪类型、`Failure` 类型、代数模型参数目录与适配器 trait |
| 持久化 | `lemma-store` | 只增不改的 JSONL 会话树与内存会话列表、以原子替换方式写入的服务商与草稿 JSON 文件、含编译期预置的服务商与模型目录（新模型的上下文窗口从内存中缓存一天的 models.dev 数据查得），以及 AES-256-GCM API 密钥加密 |
| 执行 | `lemma-exec` | 厂商线上格式适配器、HTTP 传输、models.dev 数据下载、网页搜索与抓取后端，以及可取消的文件、终端与网页搜索与抓取工具执行 |
| 引擎 | `lemma-engine` | 智能体会话运行（`send_input`、`watch_session_frames`、`watch_session_statuses`、`abort_session`，每个会话由一个状态机驱动）、steer/follow-up 队列、基于 `lemma-proto` 消息生成的 ConnectRPC 服务接口代码、路由与带错误码的业务错误，以及回环服务 |
| 宿主 | `lemma-daemon`、`lemma-napi`、`lemma-uniffi` | 守护进程二进制、Electron Node-API addon 与 Android UniFFI 门面 |

[`architecture-rules.ts`](../scripts/repo-check/architecture-rules.ts) 强制扁平 crate 布局，并在普通、开发、构建与目标平台依赖段中检查单向层依赖（[crates/AGENTS.md](../crates/AGENTS.md)）。

展示状态、UI 编排与单端特有行为留在客户端（`web/`、`desktop/`、`mobile/`）；仅三端共享的领域状态、持久化、传输契约以及模型与工具执行逻辑放入 `crates/` 下的共享 crate。

## 运行时

| 运行时 | 宿主 | 存储 | 工具 |
| --- | --- | --- | --- |
| 守护进程 | `lemma-daemon`（默认监听 `127.0.0.1:1025`，托管内嵌 `web/dist`） | `<LEMMA_DATA_DIR>/`（`lemma.lock`、`sessions/`、`providers.json`、`drafts.json`、`secrets.json`、`workspaces/`、`logs/`） | 绑定目录或每会话独立工作区 |
| 桌面端 | Electron utility process 中的 `lemma-napi` 回环服务（[desktop/AGENTS.md](../desktop/AGENTS.md)） | `<userData>/`（`lemma.lock`、`sessions/`、`providers.json`、`drafts.json`、`secrets.json`、`workspaces/`、`logs/`） | 绑定目录或每会话独立工作区 |
| Android | 经 OkHttp 访问的 `lemma-uniffi` 回环服务（[mobile/AGENTS.md](../mobile/AGENTS.md)） | `<filesDir>/`（`lemma.lock`、`sessions/`、`providers.json`、`drafts.json`、`secrets.json`、`workspaces/`、`logs/`） | 每会话独立工作区 |

三种宿主共用同一套独占加锁的数据目录布局：`lemma.lock`（单进程操作系统文件锁）、`sessions/`（只增不改的 `.jsonl` 会话日志）、`providers.json`（模型服务商与网页搜索与抓取服务商，API 密钥已加密）、`drafts.json`（输入框草稿）、`secrets.json`（首次启动时生成，存放用于 AES-256-GCM 加密的 `secret_key`）、`workspaces/`（每个未绑定目录的会话各有一个自动生成的目录，删除会话时保留）与 `logs/`（拿到目录锁后按天写入的引擎日志 `lemma.<date>.log`、桌面端主进程日志 `desktop.<date>.log` 与 Android 崩溃日志 `crash.<date>.log`，每类只保留最新 7 个文件）；备份时须同时保留 `sessions/`、`providers.json`、`drafts.json` 与 `secrets.json`。

## 传输层契约

- **传输契约与错误分类**：`proto/lemma/v1`（[proto/AGENTS.md](../proto/AGENTS.md)）定义服务接口、`ParamSpec` 模型参数元数据以及结构化消息 `Failure`（`errors.proto`），每个错误都将其作为唯一详情附加：其种类等于 Connect 错误码，其原因选择本地化文案，其 `detail` 存放原始英文诊断信息，经脱敏并截断至 8 KiB；内部错误携带 `Internal.REASON_GENERAL` 并附该诊断信息。`lemma-exec` 依据 HTTP 状态码与各格式的协议错误字段把每个服务商失败归类为 `Failure`；`lemma-core` 以 Rust 类型定义 `Failure`，由 `lemma-engine` 映射为该消息；失败的轮次把同一个 `Failure` 存入其回复消息并以它结束 `TurnError`，连接检查与模型拉取则将它作为 RPC 错误返回。
- **会话输入与事件流**：`AgentService.SendInput` 同步校验请求并启动会话运行（返回前已将用户消息追加到会话日志），或排入 `steer` / `follow-up` 输入；`AgentService.WatchSession` 按 `(epoch, after_seq)` 游标合并推送带序号的 `SessionEvent` 批次（传递终止性 `TurnOutcome` / `turn_error`；游标过期或没有可重放的事件时置 `reset`，客户端据此重新加载会话）；`AgentService.WatchSessionStatuses` 实时推送跨会话的状态变更。
- **传输通道**：全部宿主上的 ConnectRPC 处理器均通过本地回环 HTTP 提供服务：`lemma-daemon` 提供无鉴权回环访问，仅响应 `Host` 为 `localhost`、`.localhost` 子域名或回环 IP 地址的请求以防 DNS 重绑定；`lemma-napi` 与 `lemma-uniffi` 在 `127.0.0.1:<port>` 启动 `LoopbackServer`，同时校验回环 `Host` 与每次启动生成的 256 位 Bearer 凭据。

## 持久化

- **只增不改的 JSONL 会话树与内存会话列表**：`lemma-store` 将每个会话存储为只增不改的 `sessions/<session id>.jsonl` 日志（仅写入已落定的消息与元数据，不写流式占位数据），并在启动时读取全部日志，在内存中列出会话（截断残缺尾部字节，将损坏日志与头部版本不同的日志改名隔离并记录一条错误日志，跳过无法读取的日志）；`lemma-engine` 是每个会话唯一的写入者与校验者：在按会话的单一锁内先将日志截断到最后一条有效记录，以一次写入和一次同步追加一批记录，再将其应用到内存中的会话树、更新会话列表并发布事件，因此追加失败时三者均不改变，已开始的变更在请求被丢弃后仍会完成；会话在首次使用时从日志读入，在没有运行、监听者或调用使用它时离开内存，但已结束且尚无人监听过的运行会保留到首个监听者离开；分支在 `Root` 或更早一轮边界下追加节点而不改写历史，模型请求只折叠从根到叶子的上下文路径，省略兄弟分支、未获回应的工具调用以及仅面向 UI 的工具 `details`。
- **以原子替换方式写入的 JSON 文件**：`providers.json`、`drafts.json` 与 `secrets.json` 先写入同目录下的临时文件并同步到磁盘，再改名覆盖目标文件；服务商或草稿的每次更新从读取当前值到替换文件始终持有同一把锁，最后才更改内存，因此写入失败时内存保持不变。文件无法解析时，启动失败，错误信息指明该文件，文件保持原样。
- **会话删除**：删除会话时先拒绝新的输入并中止其运行，再依次删除其草稿与日志；某一步失败时会话仍在列表中且可继续使用，再次删除即可完成。会话使用的目录会保留，包括绑定的目录与自动生成的工作区。
- **解耦的服务商引用**：消息条目只记录 `provider_id`，删除服务商不会破坏历史会话与消息。
- **预置补齐与密钥加密**：预置服务商与网页搜索与抓取服务商由内置预置在编译期写入 `lemma-store`，并在引擎启动时补齐缺少的部分（`seed_defaults`），已有设置保持不变；`ProviderService` 使用由 `secrets.json` 中 `secret_key` 派生的密钥对所有非空 API 密钥做 AES-256-GCM 加密。
