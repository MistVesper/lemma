# 术语表

[English](README.md) | 中文

由 [glossary.yaml](glossary.yaml) 生成（`just glossary-gen`）。跨 crate 契约见 [architecture.zh.md](../architecture.zh.md)；单个 crate 的契约见对应 crate 的 `//!` 与 `///` 文档注释。

## 会话树

| 术语 | 英文 | 定义 | 代码锚点 |
| --- | --- | --- | --- |
| **会话** | session | 带标题、当前叶子与上次模型选择的消息树，由 `lemma-session` 管理。删除会话会一并删除其全部消息。 | `crates/shared/lemma-session/src/session.rs` |
| **叶子** | leaf | `leaf_id` 指向的活动节点；下一条用户消息追加在其下，turn 中每次追加都会移动它。 | `crates/shared/lemma-session/src/session.rs` |
| **分支** | branch | 追加在更早的 turn 边界（或根节点）而非当前叶子下的消息；分支永不改写已有节点。 | `crates/shared/lemma-session/src/tree.rs` |
| **上下文路径** | context path | 发送给模型请求的从根到叶子的消息序列，不含兄弟分支及更早中断 turn 中未获回应的工具调用。 | `crates/shared/lemma-session/src/tree.rs` |
| **消息状态** | message status | `streaming`、`done`、`aborted` 或 `error`。 | `crates/shared/lemma-session/src/message.rs` |

## Agent 循环

| 术语 | 英文 | 定义 | 代码锚点 |
| --- | --- | --- | --- |
| **turn** | turn | 由一条用户消息启动的工作：包含一个或多个 step，在模型不再请求工具、流失败或被中止时结束（`lemma-agent`）。 | `crates/shared/lemma-agent/src/agent.rs`, `crates/shared/lemma-agent/src/agent_loop.rs` |
| **step** | step | 一次模型请求及其触发的工具调用。 | `crates/shared/lemma-agent/src/agent_loop.rs` |
| **占位消息** | placeholder | 调用模型前以 `streaming` 状态追加、并在之后以最终内容、状态、用量与计时落定的助手消息。 | `crates/shared/lemma-agent/src/persist.rs` |
| **停止原因** | stop reason | 生成结束的原因（`stop`、`length`、`tool_use` 或 `aborted`）；仅当为 `tool_use` 且存在至少一次工具调用时才进入下一个 step。 | `crates/shared/lemma-core/src/message.rs` |

## Provider 与适配器

| 术语 | 英文 | 定义 | 代码锚点 |
| --- | --- | --- | --- |
| **预定义 provider** | predefined provider | 元数据与模型定义写在 `lemma-provider` 代码中、数据库行仅存 API key、启用状态与默认 API 格式的模型 provider。 | `crates/shared/lemma-provider/src/preset.rs` |
| **自定义 provider** | custom provider | 用户自建的 provider 行，自行保存标识符、显示名称、单一 API 格式、base URL、API key、路径覆盖与模型记录。 | `crates/shared/lemma-provider/src/provider_row.rs` |
| **Web provider** | web provider | Web 搜索或抓取后端配置（`native`、`exa` 或 `deepseek`），包含启用状态、可选加密 key 以及在搜索/抓取回退链中的顺序。 | `crates/shared/lemma-provider/src/web_provider_kind.rs` |
| **API 格式** | API format | 模型请求的线上协议（`openai`、`anthropic` 或 `gemini`），由 `lemma_model::ApiFormat` 定义。 | `crates/shared/lemma-model/src/endpoint.rs` |
| **模型特性** | model feature | 会改变发往该模型请求内容的模型能力标记（如工具调用）。 | `crates/shared/lemma-provider/src/provider_model.rs` |
| **适配器** | adapter | `lemma-adapter` 中的 `lemma_model::Adapter` 实现，负责规范请求/事件与特定厂商线上格式之间的转换。 | `crates/shared/lemma-adapter/src/model_adapter.rs` |

## 工具

| 术语 | 英文 | 定义 | 代码锚点 |
| --- | --- | --- | --- |
| **会话目录** | session directory | 会话中文件与 shell 工具运行的根目录：创建会话时绑定的绝对路径，或其独立工作区。 | `crates/shared/lemma-session/src/session.rs`, `crates/shared/lemma-tool/src/local_exec_env.rs` |
| **工作区** | workspace | 未绑定目录的会话在本地数据目录下生成的 `workspaces/<session id>` 目录。 | `crates/shared/lemma-agent/src/agent.rs` |
| **Web 后端** | web backend | `lemma-adapter` 中单个 Web provider 的 HTTP 客户端；Web 工具按配置顺序依次尝试已启用的后端，出错即回退。 | `crates/shared/lemma-adapter/src/web.rs`, `crates/shared/lemma-tool/src/web.rs` |

## 运行时与错误

| 术语 | 英文 | 定义 | 代码锚点 |
| --- | --- | --- | --- |
| **引擎** | engine | `lemma-engine` 中的 `Engine`：基于单个数据目录（`lemma.db`、`secrets.json`、`workspaces/`）组装的 Connect 服务。 | `crates/shared/lemma-engine/src/engine.rs` |
| **进程内引擎** | in-process engine | `lemma-engine` 中的 `InProcessEngine`：经 `InProcessTransport` 直接进程内调用、不监听网络端口的引擎（桌面端与 Android 使用）。 | `crates/shared/lemma-engine/src/in_process_engine.rs` |
| **引擎端口** | engine port | 将 Electron 渲染层直连到桌面引擎 utility process 的 `MessagePort`。 | `desktop/src/serve-engine-port.ts`, `desktop/src/engine-host.ts` |
| **加密 key** | sealed key | 由 `lemma-crypto` 用 `secrets.json` 中 `secret_key` 派生出的密钥做 AES-256-GCM 加密的 provider API key。 | `crates/shared/lemma-crypto/src/lib.rs` |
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
| LLM | LLM | 大模型 | |
| RPC | RPC | | |
| UI | UI | | 组合词写作 `Web UI`、`UI 规则` |
| URL | URL | | `base URL` 保留英文 |

### 英文类

| English | 中文 | 不要译作 | 备注 |
| --- | --- | --- | --- |
| agent | agent | 智能体、代理 | |
| commit message | commit message | 提交消息 | 指文本本身；动作与提交对象写作"提交" |
| crate | crate | 包、箱 | |
| Developer Mode | Developer Mode | 开发者模式 | Windows 系统设置项，保留首字母大写 |
| fixture | fixture | | |
| mock | mock | 模拟 | 指测试替身 |
| provider | provider | 供应商、提供商 | 文档正文保留英文；界面文案见下方"界面文案" |
| recipe | recipe | 配方 | `justfile` 命令 |
| shim | shim | 垫片 | |
| skill | skill | 技能 | |
| step | step | 步骤 | |
| token | token | 令牌、标记 | 设计 token 与模型用量 token |
| toolchain | toolchain | 工具链 | |
| trait | trait | 特征、特质 | |
| turn | turn | 轮次、回合 | |
| workspace | workspace | | Cargo/npm workspace 保留英文；`workspaces/<session id>` 目录译作"工作区" |
| worktree | worktree | 工作树 | |
| wrapper | wrapper | 包装器、封装器 | |

### 中文类

| English | 中文 | 不要译作 | 备注 |
| --- | --- | --- | --- |
| alert dialog | 确认对话框 | 警告框 | `AlertDialog` 组件 |
| API format | API 格式 | 方言、协议 | |
| composer | 输入框面板 | 编辑器 | |
| elevation | 层级 | 海拔、高度 | |
| hairline | 细线 | 发丝线 | |
| model feature | 模型特性 | 模型能力、模型功能 | |
| overlay | 浮层 | 覆盖层 | |
| pair | 配对 | | 中英文对照文件组 |
| palette | 色板 | 调色板 | |
| placeholder | 占位消息 | | |
| predefined provider | 预定义 provider | 内置 provider | |
| primitive | 原语 | | Base UI 原语 |
| sealed key | 加密 key | | |
| secret key | 主密钥 | 加密密钥 | `secrets.json` 中的 `secret_key` |
| session | 会话 | 对话 | |
| toast | 提示消息 | 吐司 | `sonner` 的 `toast` |
| tool calling | 工具调用 | 函数调用 | |
| tooltip | 工具提示 | 提示、气泡提示 | `Tooltip` 组件 |
| utility class | 工具类 | 实用类 | Tailwind 工具类 |
| vendor | 厂商 | 供应商 | |

### 界面文案

| English | 中文 | 不要译作 | 备注 |
| --- | --- | --- | --- |
| provider | 服务商 | 供应商、提供商 | 只用于界面文案；文档正文保留 provider |
