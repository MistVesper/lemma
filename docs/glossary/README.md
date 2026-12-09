# Glossary

English | [中文](README.zh.md)

Generated from [glossary.yaml](glossary.yaml) (`just glossary-gen`). Cross-crate contracts live in [architecture.md](../architecture.md); single-crate contracts live in each crate's `//!` and `///` doc comments.

## Session tree

| Term | Chinese | Definition | Anchors |
| --- | --- | --- | --- |
| **session** | 会话 | An append-only JSONL event log (`sessions/<session id>.jsonl`) forming a tree of settled messages with a title, an active leaf, and an optional bound directory, indexed in `session_index` and owned by `lemma-session`. Deleting a session removes its log and index row. | `crates/shared/lemma-session/src/session.rs`, `crates/shared/lemma-session/src/session_entry.rs` |
| **blob store** | blob 存储 | The SHA-256 content-addressed binary store under `blobs/<sha256>` in the data directory, owned by `lemma-session`. | `crates/shared/lemma-session/src/blob_store.rs` |
| **leaf** | 叶子 | The active node `leaf_id` points at; the next user message appends under it, and every append in a turn moves it. | `crates/shared/lemma-session/src/session.rs` |
| **branch** | 分支 | A message appended under an earlier turn boundary (or root) instead of the leaf; branches never rewrite existing nodes. | `crates/shared/lemma-session/src/tree.rs` |
| **context path** | 上下文路径 | The root-to-leaf message sequence sent to a model request, excluding sibling branches and unanswered tool calls from earlier interrupted turns. | `crates/shared/lemma-session/src/tree.rs` |
| **message status** | 消息状态 | `done`, `aborted`, or `error`. | `crates/shared/lemma-session/src/message.rs` |

## Agent loop

| Term | Chinese | Definition | Anchors |
| --- | --- | --- | --- |
| **turn** | 轮 | The work started by one user message: one or more steps ending when the model requests no tools, a stream fails, or the turn is aborted (`lemma-agent`). | `crates/shared/lemma-agent/src/agent.rs`, `crates/shared/lemma-agent/src/agent_loop.rs` |
| **step** | 步骤 | One model request plus the tool calls it requests. | `crates/shared/lemma-agent/src/agent_loop.rs` |
| **steer** | steer | Input queued on a running session that interrupts after the active tool call finishes, skipping remaining tool calls of that step and continuing with the new user message. | `crates/shared/lemma-agent/src/send_input.rs`, `crates/shared/lemma-agent/src/agent_loop.rs` |
| **follow-up** | follow-up | Input queued on a running session that starts the next turn automatically right after the active turn finishes. | `crates/shared/lemma-agent/src/send_input.rs`, `crates/shared/lemma-agent/src/agent_loop.rs` |
| **stop reason** | 停止原因 | Why a generation ended (`stop`, `length`, `tool_use`, or `aborted`); only `tool_use` with at least one tool call starts another step. | `crates/shared/lemma-core/src/message.rs` |

## Providers and adapters

| Term | Chinese | Definition | Anchors |
| --- | --- | --- | --- |
| **predefined provider** | 预置服务商 | A single-format model provider seeded from `lemma-provider`'s built-in catalog with default endpoints and models, whose stored database row remains editable and can be reset to preset defaults. | `crates/shared/lemma-provider/src/preset.rs` |
| **custom provider** | 自定义服务商 | A user-defined provider row storing its own identifier, display name, single API format, base URL, API key, path overrides, and model records. | `crates/shared/lemma-provider/src/provider_row.rs` |
| **web provider** | 网页搜索与抓取服务商 | A web search or fetch backend configuration (`native`, `exa`, or `deepseek`) with its enabled flag, optional encrypted API key, and ordering in search/fetch fallback chains. | `crates/shared/lemma-provider/src/web_provider_kind.rs` |
| **API format** | API 格式 | The wire protocol of a model request (`openai`, `openai_responses`, `anthropic`, or `gemini`), defined by `lemma_model::ApiFormat`. | `crates/shared/lemma-model/src/endpoint.rs` |
| **model feature** | 模型特性 | A format-specific wire-field capability (with optional allowed values, range bounds, and session default) declared on a model and intersected with per-turn request options. | `crates/shared/lemma-provider/src/provider_model.rs` |
| **adapter** | 适配器 | A `lemma_model::Adapter` implementation in `lemma-adapter` translating between canonical requests/events and one vendor wire format. | `crates/shared/lemma-adapter/src/model_adapter.rs` |

## Tools

| Term | Chinese | Definition | Anchors |
| --- | --- | --- | --- |
| **session directory** | 会话目录 | The root directory a session's file and shell tools run in: either the absolute directory bound when creating the session, or its per-session workspace. | `crates/shared/lemma-session/src/session.rs`, `crates/shared/lemma-tool/src/local_exec_env.rs` |
| **workspace** | 工作区 | The generated `workspaces/<session id>` directory under the local data directory for a session created without a bound directory. | `crates/shared/lemma-agent/src/agent.rs` |
| **web backend** | 网页搜索与抓取后端 | One web provider's HTTP client in `lemma-adapter`; web tools try enabled backends in configured order and fall back on any error. | `crates/shared/lemma-adapter/src/web.rs`, `crates/shared/lemma-tool/src/web.rs` |

## Runtimes and errors

| Term | Chinese | Definition | Anchors |
| --- | --- | --- | --- |
| **engine** | 引擎 | `Engine` in `lemma-engine`: the Connect services assembled over one data directory (`lemma.db`, `sessions/`, `blobs/`, `secrets.json`, `workspaces/`). | `crates/shared/lemma-engine/src/engine.rs` |
| **in-process engine** | 进程内引擎 | `InProcessEngine` in `lemma-engine`: an engine invoked directly through `InProcessTransport` without a network listener (used by desktop and Android). | `crates/shared/lemma-engine/src/in_process_engine.rs` |
| **engine port** | 引擎端口 | The `MessagePort` connecting the Electron renderer directly to the desktop engine utility process. | `desktop/src/serve-engine-port.ts`, `desktop/src/engine-host.ts` |
| **error reason** | 错误原因 | A closed `ErrorReason` value in `errors.proto` attached as an `ErrorInfo` detail for localized business errors; infrastructure failures omit it (internal errors). | `proto/lemma/v1/errors.proto` |

## Terminology

Bilingual translation and UI wording rules shared across documentation and client locales:

- Use the `Chinese` column in Simplified Chinese prose; when it matches `English`, keep the English term untranslated.
- Never use renderings listed under `Do not use`.
- Keep lowercase English-retained terms lowercase in running prose; capitalize at the start of headings, table cells, paragraphs, or bold lead-ins.
- Keep code identifiers, commands, paths, and fenced code blocks verbatim.
- Follow surrounding precedent for unlisted terms; with no precedent, keep English and note it in the commit body for addition to [glossary.yaml](glossary.yaml).

### Abbreviations

| English | Chinese | Do not use | Notes |
| --- | --- | --- | --- |
| API | API | | |
| CI | CI | | |
| CSS | CSS | | |
| RPC | RPC | | |
| UI | UI | | Compounds: `UI 规则` |
| URL | URL | | Translate `base URL` as `接口地址` |

### English-retained terms

| English | Chinese | Do not use | Notes |
| --- | --- | --- | --- |
| crate | crate | Rust 包、代码箱 | |
| fixture | fixture | | |
| follow-up | follow-up | | |
| mock | mock | 测试模拟 | Test double |
| recipe | recipe | 配方 | `justfile` command |
| shim | shim | 垫片 | |
| steer | steer | | |
| trait | trait | Rust 特征、特质 | |
| workspace | workspace | | Keep Cargo/npm `workspace` in English; translate `workspaces/<session id>` as 工作区 |
| worktree | worktree | 工作树 | |
| wrapper | wrapper | 包装器、封装器 | |

### Chinese terms

| English | Chinese | Do not use | Notes |
| --- | --- | --- | --- |
| agent | 智能体 | 代理 | |
| alert dialog | 确认对话框 | 警告框 | `AlertDialog` component |
| API format | API 格式 | API 方言、API 协议 | |
| API key | API 密钥 | API key、加密 key | |
| base URL | 接口地址 | Base URL、base URL | |
| branch | 分支 | 分叉 | |
| commit message | 提交信息 | 提交消息 | The commit text itself; the action or commit object is 'commit' |
| composer | 输入框面板 | 撰写器 | |
| design token | 设计令牌 | | Design system token in `design/tokens.json` |
| Developer Mode | 开发者模式 | | Windows system setting |
| dialog | 对话框 | | `Dialog` component |
| elevation | 层级 | 海拔 | |
| hairline | 细线 | 发丝线 | |
| LLM | 大模型 | | |
| model feature | 模型特性 | 模型能力、模型功能 | |
| overlay | 浮层 | 覆盖层 | |
| pair | 配对 | | Bilingual Markdown file group |
| palette | 色板 | 调色板 | |
| predefined provider | 预置服务商 | 预定义、内置服务商、内置 provider、预定义 provider | |
| primitive | 原语 | | Base UI primitive |
| provider | 服务商 | 供应商、提供商 | |
| secret key | 主密钥 | 加密密钥 | `secret_key` in `secrets.json` |
| session | 会话 | 对话 | |
| shell | 终端 | | Shell execution tool (currently named `bash` in code) |
| skill | 技能 | | |
| step | 步骤 | | |
| toast | 提示消息 | 吐司 | `sonner` `toast` |
| token | 词元 | 令牌 | Model usage token; design tokens use 设计令牌 |
| tool calling | 工具调用 | 函数调用 | |
| toolchain | 工具链 | | |
| tooltip | 工具提示 | 气泡提示 | `Tooltip` component |
| turn | 轮 | 回合 | |
| utility class | 工具类 | 实用类 | Tailwind utility class |
| vendor | 厂商 | 供应商 | Upstream model API vendor (OpenAI, Anthropic, Google) |
| web | 网页端 | | Browser client platform; web search/fetch capability uses 网页搜索与抓取 |
| web backend | 网页搜索与抓取后端 | Web 后端、Web 工具 | |
| web provider | 网页搜索与抓取服务商 | Web provider、Web 服务商 | |
