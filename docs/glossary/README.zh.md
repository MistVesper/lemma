# 术语表

[English](README.md) | 中文

由 [glossary.yaml](glossary.yaml) 生成（`just glossary-gen`）。跨 crate 契约见 [architecture.zh.md](../architecture.zh.md)；单个 crate 的契约见对应 crate 的 `//!` 与 `///` 文档注释。

## 会话树

| 术语 | 英文 | 定义 | 代码锚点 |
| --- | --- | --- | --- |
| **会话** | session | 由追加写入的 JSONL 事件日志（`sessions/<session id>.jsonl`）构成的已落定消息树，带标题、当前叶子与可选绑定目录，索引于 `session_index` 并由 `lemma-session` 管理。删除会话会一并删除其日志与索引行。 | `crates/shared/lemma-session/src/session.rs`, `crates/shared/lemma-session/src/session_entry.rs` |
| **blob 存储** | blob store | 数据目录下 `blobs/<sha256>` 中的 SHA-256 内容寻址二进制存储，由 `lemma-session` 管理。 | `crates/shared/lemma-session/src/blob_store.rs` |
| **叶子** | leaf | `leaf_id` 指向的活动节点；下一条用户消息追加在其下，每一轮中的每次追加都会移动它。 | `crates/shared/lemma-session/src/session.rs` |
| **分支** | branch | 追加在更早一轮边界（或根节点）而非当前叶子下的消息；分支永不改写已有节点。 | `crates/shared/lemma-session/src/tree.rs` |
| **上下文路径** | context path | 发送给模型请求的从根到叶子的消息序列，不含兄弟分支及更早中断的轮中未获回应的工具调用。 | `crates/shared/lemma-session/src/tree.rs` |
| **消息状态** | message status | `done`、`aborted` 或 `error`。 | `crates/shared/lemma-session/src/message.rs` |

## 智能体循环

| 术语 | 英文 | 定义 | 代码锚点 |
| --- | --- | --- | --- |
| **轮** | turn | 由一条用户消息启动的工作：包含一个或多个步骤，在模型不再请求工具、流失败或本轮被中止时结束（`lemma-agent`）。 | `crates/shared/lemma-agent/src/agent.rs`, `crates/shared/lemma-agent/src/agent_loop.rs` |
| **步骤** | step | 一次模型请求及其触发的工具调用。 | `crates/shared/lemma-agent/src/agent_loop.rs` |
| **steer** | steer | 在运行中会话上排队的输入：待当前工具调用结束后立即打断，跳过该步骤剩余未执行的工具调用并接入新用户消息继续执行。 | `crates/shared/lemma-agent/src/send_input.rs`, `crates/shared/lemma-agent/src/agent_loop.rs` |
| **follow-up** | follow-up | 在运行中会话上排队的输入：待当前轮完成后自动接续启动下一轮。 | `crates/shared/lemma-agent/src/send_input.rs`, `crates/shared/lemma-agent/src/agent_loop.rs` |
| **停止原因** | stop reason | 生成结束的原因（`stop`、`length`、`tool_use` 或 `aborted`）；仅当为 `tool_use` 且存在至少一次工具调用时才进入下一步骤。 | `crates/shared/lemma-core/src/message.rs` |

## 服务商与适配器

| 术语 | 英文 | 定义 | 代码锚点 |
| --- | --- | --- | --- |
| **预置服务商** | predefined provider | 由 `lemma-provider` 内置目录自动补齐默认接口地址与模型列表的单一格式模型服务商；其数据库行支持自定义编辑，也可重置回预置默认值。 | `crates/shared/lemma-provider/src/preset.rs` |
| **自定义服务商** | custom provider | 用户自建的服务商行，自行保存标识符、显示名称、单一 API 格式、接口地址、API 密钥、路径覆盖与模型记录。 | `crates/shared/lemma-provider/src/provider_row.rs` |
| **网页搜索与抓取服务商** | web provider | 网页搜索与抓取的后端配置（`native`、`exa` 或 `deepseek`），包含启用状态、可选的加密 API 密钥以及在搜索与抓取回退链中的顺序。 | `crates/shared/lemma-provider/src/web_provider_kind.rs` |
| **API 格式** | API format | 模型请求的线上协议（`openai`、`openai_responses`、`anthropic` 或 `gemini`），由 `lemma_model::ApiFormat` 定义。 | `crates/shared/lemma-model/src/endpoint.rs` |
| **模型特性** | model feature | 在模型上按 API 格式声明并与每轮请求参数求交的线上字段级特性（可含允许取值子集、数值范围与会话初始默认值）。 | `crates/shared/lemma-provider/src/provider_model.rs` |
| **适配器** | adapter | `lemma-adapter` 中的 `lemma_model::Adapter` 实现，负责规范请求/事件与特定厂商线上格式之间的转换。 | `crates/shared/lemma-adapter/src/model_adapter.rs` |

## 工具

| 术语 | 英文 | 定义 | 代码锚点 |
| --- | --- | --- | --- |
| **会话目录** | session directory | 会话中文件与终端工具运行的根目录：创建会话时绑定的绝对路径，或其独立工作区。 | `crates/shared/lemma-session/src/session.rs`, `crates/shared/lemma-tool/src/local_exec_env.rs` |
| **工作区** | workspace | 未绑定目录的会话在本地数据目录下生成的 `workspaces/<session id>` 目录。 | `crates/shared/lemma-agent/src/agent.rs` |
| **网页搜索与抓取后端** | web backend | `lemma-adapter` 中单个网页搜索与抓取服务商的 HTTP 客户端；网页搜索与抓取工具按配置顺序依次尝试已启用的后端，出错即回退。 | `crates/shared/lemma-adapter/src/web.rs`, `crates/shared/lemma-tool/src/web.rs` |

## 运行时与错误

| 术语 | 英文 | 定义 | 代码锚点 |
| --- | --- | --- | --- |
| **引擎** | engine | `lemma-engine` 中的 `Engine`：基于单个数据目录（`lemma.db`、`sessions/`、`blobs/`、`secrets.json`、`workspaces/`）组装的 Connect 服务。 | `crates/shared/lemma-engine/src/engine.rs` |
| **进程内引擎** | in-process engine | `lemma-engine` 中的 `InProcessEngine`：经 `InProcessTransport` 直接进程内调用、不监听网络端口的引擎（桌面端与 Android 使用）。 | `crates/shared/lemma-engine/src/in_process_engine.rs` |
| **引擎端口** | engine port | 将 Electron 渲染层直连到桌面引擎 utility process 的 `MessagePort`。 | `desktop/src/serve-engine-port.ts`, `desktop/src/engine-host.ts` |
| **错误原因** | error reason | `errors.proto` 中封闭枚举 `ErrorReason` 的取值，作为 `ErrorInfo` 详情附加用于本地化业务错误；基础设施失败不带此项（内部错误）。 | `proto/lemma/v1/errors.proto` |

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
| workspace | workspace | | Cargo/npm workspace 保留英文；`workspaces/<session id>` 目录译作"工作区" |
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
| hairline | 细线 | 发丝线 | |
| LLM | 大模型 | | |
| model feature | 模型特性 | 模型能力、模型功能 | |
| overlay | 浮层 | 覆盖层 | |
| pair | 配对 | | 中英文对照文件组 |
| palette | 色板 | 调色板 | |
| predefined provider | 预置服务商 | 预定义、内置服务商、内置 provider、预定义 provider | |
| primitive | 原语 | | Base UI 原语 |
| provider | 服务商 | 供应商、提供商 | |
| secret key | 主密钥 | 加密密钥 | `secrets.json` 中的 `secret_key` |
| session | 会话 | 对话 | |
| shell | 终端 | | 命令执行工具（当前代码工具名为 `bash`） |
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
