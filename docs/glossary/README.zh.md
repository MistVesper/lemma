# 术语表

[English](README.md) | 中文

由 [glossary.yaml](glossary.yaml) 生成（`just glossary-gen`）。跨 crate 契约见 [architecture.zh.md](../architecture.zh.md)；单个 crate 的契约见对应 crate 的 `//!` 与 `///` 文档注释。

## 会话树

| 术语 | 英文 | 定义 | 代码锚点 |
| --- | --- | --- | --- |
| **会话** | session | 由追加写入的 JSONL 事件日志（`sessions/<session id>.jsonl`）构成的已落定消息树，带标题、当前叶子与任意数量的绑定目录，由 `lemma-session` 持久化、仅经 `lemma-engine` 写入。删除会话会一并删除其草稿、自动生成的 `scratch/<session id>` 目录（如有）与日志，并保留绑定目录与命名工作区。 | `crates/lemma-session/src/session.rs`, `crates/lemma-session/src/session_entry.rs` |
| **草稿** | draft | 某个会话（或尚未创建的会话）中未发送的输入框文本，经 `wire` 请求 `SetDraft` 存于 `drafts.json`；客户端在输入停顿、切换会话或停止时保存草稿。会话列表流将每个会话的草稿推送给所有客户端。 | `crates/lemma-session/src/session_service/drafts.rs` |
| **叶子** | leaf | `leaf_id` 指向的活动节点；下一条用户消息追加在其下，每一轮中的每次追加都会移动它。 | `crates/lemma-session/src/session.rs` |
| **分支** | branch | 追加在更早一轮边界（或根节点）而非当前叶子下的消息；分支永不改写已有节点。 | `crates/lemma-session/src/branch_target.rs` |
| **上下文路径** | context path | 发送给模型请求的从根到叶子的消息序列，不含兄弟分支及更早中断的轮中未获回应的工具调用。 | `crates/lemma-session/src/loaded_tree.rs` |
| **消息状态** | message status | `done`、`aborted` 或 `error`。 | `crates/lemma-session/src/message.rs` |

## 智能体循环

| 术语 | 英文 | 定义 | 代码锚点 |
| --- | --- | --- | --- |
| **轮** | turn | 由一条用户消息启动的工作：包含一个或多个步骤，在模型不再请求工具、流失败或本轮被中止时结束（`lemma-engine`）。 | `crates/lemma-engine/src/agent/service.rs`, `crates/lemma-engine/src/agent/turn.rs` |
| **步骤** | step | 一次模型请求及其触发的工具调用。 | `crates/lemma-engine/src/agent/work.rs` |
| **steer** | steer | 在运行中会话上排队的输入：待当前工具调用结束后立即打断，跳过该步骤剩余未执行的工具调用并接入新用户消息继续执行。文档在两种语言中都保留 `steer`，中文客户端的按钮显示为 `插话`。 | `crates/lemma-engine/src/agent/send_input.rs`, `crates/lemma-engine/src/agent/transition.rs` |
| **follow-up** | follow-up | 在运行中会话上排队的输入：待当前轮完成后自动接续启动下一轮。文档在两种语言中都保留 `follow-up`，中文客户端的按钮显示为 `排队发送`。 | `crates/lemma-engine/src/agent/send_input.rs`, `crates/lemma-engine/src/agent/transition.rs` |
| **停止原因** | stop reason | 生成结束的原因（`stop`、`length`、`tool_use` 或 `aborted`）；仅当为 `tool_use` 且存在至少一次工具调用时才进入下一步骤。 | `crates/lemma-core/src/message.rs` |
| **上下文更新** | context update | 会话目录、日期等动态环境值与上下文路径上最近一次记录不同时，存于用户消息且独立于用户文本的 `ContextUpdate`。模型具备 `inline_instructions` 时，其 `<environment_context>` 块作为指令消息发送给模型，否则作为用户消息中独立的文本块发送；发送给客户端的消息不含该内容。 | `crates/lemma-session/src/message.rs` |

## 服务商与适配器

| 术语 | 英文 | 定义 | 代码锚点 |
| --- | --- | --- | --- |
| **预置服务商** | predefined provider | 由 `presets/*.json` 编译进 `lemma-provider` 的厂商，提供固定的一个或多个端点；设置更改后，`providers.json` 才存储其条目并覆盖预置设置。启用预置服务商的端点需在 `auth.db` 中设置 API 密钥；`ResetProvider` 从 `providers.json` 删除该条目，并从 `auth.db` 删除该服务商的全部密钥。 | `crates/lemma-provider/src/preset.rs`, `crates/lemma-provider/src/stored_provider.rs` |
| **自定义服务商** | custom provider | 用户在 `providers.json` 中创建的服务商，包含不可修改的标识符（`[a-z0-9._-]+`）、显示名称，以及一个或多个端点（在 `auth.db` 中的 API 密钥可选），端点经 `AddProviderEndpoint` 与 `RemoveProviderEndpoint` 增删。 | `crates/lemma-provider/src/stored_provider.rs` |
| **端点** | endpoint | 服务商在单个 `ApiFormat` 下的连接（`ProviderEndpoint`），以 `<provider id>:<API format>` 标识（每种格式至多一个，按 `ApiFormat` 规范顺序排列）。每个端点各有启用状态、接口地址、请求路径覆盖、模型，以及存于 `auth.db` 中键名为 `endpoint:<provider id>:<API format>` 的 API 密钥。 | `crates/lemma-core/src/endpoint_id.rs`, `crates/lemma-core/src/wire/provider.rs` |
| **网页搜索与抓取服务商** | web provider | 网页搜索与抓取的后端配置（`native`、`exa` 或 `deepseek`），包含启用状态、可选的 API 密钥以及在搜索与抓取回退链中的顺序。 | `crates/lemma-provider/src/web_provider_kind.rs` |
| **API 格式** | API format | 模型请求的线上协议，由 `lemma_core::ApiFormat` 按规范顺序定义：`openai-responses`、`openai-chat-completions`、`anthropic-messages` 与 `google-generative-ai`。 | `crates/lemma-core/src/api_format.rs` |
| **模型特性** | model feature | 在模型上按 API 格式声明并与每轮请求参数共同解析的线上参数规格（`ParamSpec`）或静态开关（`CapabilityKey`）。 | `crates/lemma-provider/src/provider_model.rs`, `crates/lemma-core/src/capability_key.rs`, `crates/lemma-core/src/model_param.rs` |
| **参数目录** | parameter catalog | `lemma-core` 中的 `PARAM_CATALOG`：各 `ApiFormat` 支持的请求参数的编译期注册表，声明每个参数键的值域模板、默认值、`ParamSurface`、线上字段路径、分组、步进值、适用厂商与推理标记。`validate_and_normalize_params` 据此校验并按目录顺序规范化模型的 `ParamSpec` 列表，`param_controls` 结合会话已存状态将已挂载规格解析为控件，`ListProvidersReply` 以 `param_catalog` 将其下发给客户端。 | `crates/lemma-core/src/param_catalog.rs`, `crates/lemma-core/src/param_catalog_data.rs`, `crates/lemma-core/src/param_controls.rs`, `crates/lemma-core/src/wire/provider_catalog.rs` |
| **模型注册表** | model registry | `lemma-provider` 中的 `ModelRegistry`：models.dev v2 API 发布的模型元数据，读取自内置快照或更新的 `cache/model_registry.json`，并在后台刷新。`NewModels` 对与预置精确匹配的模型直接复制预置，对注册表收录的其他模型按该元数据构建，其余模型采用 API 格式的默认值。 | `crates/lemma-provider/src/model_catalog.rs`, `crates/lemma-provider/src/model_registry.rs`, `crates/lemma-provider/src/models_dev.rs`, `crates/lemma-provider/src/published_model.rs` |
| **适配器** | adapter | `lemma-ai` 中 `ModelAdapter` 的一个变体，负责规范请求/事件与特定厂商线上格式之间的转换。 | `crates/lemma-ai/src/model_adapter.rs` |

## 工具

| 术语 | 英文 | 定义 | 代码锚点 |
| --- | --- | --- | --- |
| **会话目录** | session directory | 会话中文件与终端工具的根目录：会话绑定的任一规范路径目录（宿主机目录或命名工作区 `workspaces/<name>`，各目录地位相同），未绑定目录时为自动生成的 `scratch/<session id>` 目录。数据目录及其中 `workspaces/<name>` 以外的任何目录都不能绑定。绑定多个目录时，文件工具要求绝对路径，`shell` 要求显式传入 `workdir`。 | `crates/lemma-session/src/session.rs`, `crates/lemma-workspace/src/local_exec_env.rs`, `crates/lemma-workspace/src/host_directory_list.rs` |
| **工作区** | workspace | 用户在本地数据目录下创建的命名目录 `workspaces/<name>`，可由一个或多个会话绑定。客户端通过 `ListWorkspaces`、`CreateWorkspace` 与 `DeleteWorkspace` 管理工作区；仍有会话绑定该工作区时，`DeleteWorkspace` 以 `WorkspaceInUse` 拒绝删除。 | `crates/lemma-workspace/src/workspace_service.rs`, `crates/lemma-engine/src/agent/service.rs` |
| **执行环境** | execution environment | 经 `GetEnvironment` 与 `UpdateEnvironment` 读写、存于 `environment.json` 的所选终端（`shell`）、`PATH` 目录列表（`extra_path`）与环境变量（`variables`）。它们应用于 `shell` 子进程；`<environment_context>` 写明执行命令的终端，模型请求不包含目录列表与环境变量。宿主机缺少 `HOME` 时，命令以会话的唯一根目录为回退值，绑定多个根目录时则以数据目录下的 `workspaces/` 为回退值；宿主机缺少 `TMPDIR` 时，以数据目录下的 `tmp/` 为回退值。 | `crates/lemma-workspace/src/host_shell.rs`, `crates/lemma-workspace/src/local_exec_env.rs`, `crates/lemma-workspace/src/environment_service.rs` |
| **网页搜索与抓取后端** | web backend | `lemma-tool` 中单个网页搜索与抓取服务商的 HTTP 客户端；网页搜索与抓取工具按配置顺序依次尝试已启用的后端，出错即回退。 | `crates/lemma-tool/src/web/web_search_backend.rs`, `crates/lemma-tool/src/web/web_fetch_backend.rs` |

## 运行时与错误

| 术语 | 英文 | 定义 | 代码锚点 |
| --- | --- | --- | --- |
| **引擎** | engine | `lemma-engine` 中的 `Engine`：基于单个独占加锁数据目录（`lemma.lock`、`sessions/`、`providers.json`、`auth.db`、`environment.json`、`drafts.json`、`cache/`、`workspaces/`、`scratch/`、`logs/`）应答 `wire` 请求与事件流订阅。 | `crates/lemma-engine/src/engine.rs` |
| **会话视图状态** | session surface | `lemma-surface` 中的 `SessionSurface`：网页端、桌面端与 Android 共用的状态机，保存单个已打开会话的视图状态，以零 I/O 方式将用户操作、引擎应答与事件流批次归约为轮次增量、步骤详情、会话树与副作用；副作用由客户端执行，其结果按票据回报。 | `crates/lemma-surface/src/session_surface.rs` |
| **会话列表流** | session list stream | `WatchSessions` 订阅推送的帧：首帧为完整会话列表，后续各帧为自上一帧以来变更或删除的会话。引擎由 `SessionTable` 发布这些帧，各客户端以 `SessionList` 归约。 | `crates/lemma-engine/src/agent/session_table.rs`, `crates/lemma-surface/src/session_list.rs` |
| **事件游标** | event cursor | 随 `WatchSessionRequest` 发送的 `(epoch, after_seq)` 对，用于续接会话的 `WatchSession` 事件流。`epoch`（`>= 1`）在会话离开内存后变更（传入 `0` 跳过 epoch 校验），`seq` 在同一 epoch 内自 `1` 起单调递增（`after_seq: 0` 从当前或保留的最近一次运行起点重放）。当游标过期、落入已省略的工具输出或滞后超过工具输出保留上限时，引擎发送 `SessionFrame::Reset`，触发客户端重新加载会话消息。 | `crates/lemma-core/src/wire/watch_request.rs`, `crates/lemma-core/src/wire/watch_frame.rs`, `crates/lemma-engine/src/agent/session_watch.rs` |
| **会话控制权** | session control | 单个客户端连接变更会话的权利，各连接看到的取值为 `Yours`、`Free` 或 `Elsewhere`。`TakeControl` 可从任何其他连接取得控制权，`ReleaseControl` 或关闭连接会释放控制权。其他客户端在锁定的输入框面板中显示实时草稿，仍可用 `AbortSession` 停止运行。 | `crates/lemma-engine/src/agent/session_table.rs`, `crates/lemma-surface/src/composer_control.rs` |
| **失败** | failure | `lemma-core` 中的 `Failure` 类型，随引擎的每个错误返回：其 `FailureReason` 选择 `i18n/messages/failure.yaml` 中的本地化文案，其中 `InvalidFields` 列出请求的字段校验错误；`detail` 存放原始英文诊断信息。 | `crates/lemma-core/src/failure.rs` |

## 术语译法

文档与客户端界面共用的中英术语与译法规则：

- 中文正文使用"中文"列的用词；该列为英文时保留英文不翻译。
- "不要译作"列为禁止使用的译法。
- 英文类术语在正文中小写；位于标题、表格单元格、段落或加粗引导语开头时首字母大写。
- 代码标识符、命令、路径与围栏代码块保持原样。
- 未列出的术语先沿用周围文档已有的译法；没有先例时保留英文，并在提交说明中注明以便加入 [glossary.yaml](glossary.yaml)。

### 缩写类

| English | 中文 | 不要译作 | 备注 |
| --- | --- | --- | --- |
| API | API | | |
| CI | CI | | |
| CSS | CSS | | |
| RPC | RPC | | |
| UI | UI | | 组合词写作 `UI 规则` |
| URL | URL | | `base URL` 译作「接口地址」 |

### 英文类

| English | 中文 | 不要译作 | 备注 |
| --- | --- | --- | --- |
| crate | crate | Rust 包、代码箱 | |
| fixture | fixture | | |
| follow-up | follow-up | | |
| mock | mock | 测试模拟 | 指测试替身 |
| recipe | recipe | 配方 | `justfile` 命令 |
| shim | shim | 垫片 | |
| steer | steer | | |
| trait | trait | Rust 特征、特质 | |
| workspace | workspace | | Cargo/npm workspace 保留英文；`workspaces/<name>` 目录译作"工作区" |
| worktree | worktree | 工作树 | |
| wrapper | wrapper | 包装器、封装器 | |

### 中文类

| English | 中文 | 不要译作 | 备注 |
| --- | --- | --- | --- |
| agent | 智能体 | 代理 | |
| alert dialog | 确认对话框 | 警告框 | `AlertDialog` 组件 |
| API format | API 格式 | API 方言、API 协议 | |
| API key | API 密钥 | API key、加密 key | |
| base URL | 接口地址 | Base URL、base URL | |
| branch | 分支 | 分叉 | |
| commit message | 提交信息 | 提交消息 | 指文本本身；动作与提交对象写作"提交" |
| composer | 输入框面板 | 撰写器 | |
| design token | 设计令牌 | | `design/tokens.json` 中的设计系统令牌 |
| Developer Mode | 开发者模式 | | Windows 系统设置项 |
| dialog | 对话框 | | `Dialog` 组件 |
| elevation | 层级 | 海拔 | |
| endpoint | 端点 | 接入点、终结点 | |
| hairline | 细线 | 发丝线 | |
| LLM | 大模型 | | |
| model feature | 模型特性 | 模型能力、模型功能 | |
| overlay | 浮层 | 覆盖层 | |
| pair | 配对 | | 中英文对照文件组 |
| palette | 色板 | 调色板 | |
| predefined provider | 预置服务商 | 预定义、内置服务商、内置 provider、预定义 provider | |
| primitive | 原语 | | Base UI 原语 |
| provider | 服务商 | 供应商、提供商 | |
| proxy | 代理服务器 | | Lemma 与服务商之间的网络代理服务器 |
| session | 会话 | 对话 | |
| session list stream | 会话列表流 | 会话目录流 | |
| shell | 终端 | | 命令执行工具 `shell`，以及执行其命令的宿主机程序，如 `pwsh` 或 `bash` |
| skill | 技能 | | |
| step | 步骤 | | |
| toast | 提示消息 | 吐司 | `sonner` 的 `toast` |
| token | 词元 | 令牌 | 指模型用量词元；设计系统使用「设计令牌」 |
| tool calling | 工具调用 | 函数调用 | |
| toolchain | 工具链 | | |
| tooltip | 工具提示 | 气泡提示 | `Tooltip` 组件 |
| turn | 轮 | 回合 | |
| utility class | 工具类 | 实用类 | Tailwind 工具类 |
| vendor | 厂商 | 供应商 | 制定上游模型 API 规范的厂商（OpenAI、Anthropic、Google） |
| web | 网页端 | | 指浏览器客户端平台；联网检索能力译作「网页搜索与抓取」 |
| web backend | 网页搜索与抓取后端 | Web 后端、Web 工具 | |
| web provider | 网页搜索与抓取服务商 | Web provider、Web 服务商 | |
