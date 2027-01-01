# Glossary

English | [中文](README.zh.md)

Generated from [glossary.yaml](glossary.yaml) (`just glossary-gen`). Cross-crate contracts live in [architecture.md](../architecture.md); single-crate contracts live in each crate's `//!` and `///` doc comments.

## Session tree

| Term | Chinese | Definition | Anchors |
| --- | --- | --- | --- |
| **session** | 会话 | An append-only JSONL event log (`sessions/<session id>.jsonl`) forming a tree of settled messages with a title, an active leaf, and any number of bound directories, persisted by `lemma-session`, and written only through `lemma-engine`. Deleting a session removes its draft, its generated `scratch/<session id>` directory when present, and its log, and keeps bound directories and named workspaces. | `crates/lemma-session/src/session.rs`, `crates/lemma-session/src/session_entry.rs` |
| **draft** | 草稿 | The unsent composer text of one session, or of the session not created yet, stored in `drafts.json` through the `wire` request `SetDraft`; clients save it after a typing pause and when they switch sessions or stop. The session list stream carries the draft of each session to every client. | `crates/lemma-session/src/session_service/drafts.rs` |
| **leaf** | 叶子 | The active node `leaf_id` points at; the next user message appends under it, and every append in a turn moves it. | `crates/lemma-session/src/session.rs` |
| **branch** | 分支 | A message appended under an earlier turn boundary (or root) instead of the leaf; branches never rewrite existing nodes. | `crates/lemma-session/src/branch_target.rs` |
| **context path** | 上下文路径 | The root-to-leaf message sequence sent to a model request, excluding sibling branches and unanswered tool calls from earlier interrupted turns. | `crates/lemma-session/src/loaded_tree.rs` |
| **message status** | 消息状态 | `done`, `aborted`, or `error`. | `crates/lemma-session/src/message.rs` |

## Agent loop

| Term | Chinese | Definition | Anchors |
| --- | --- | --- | --- |
| **turn** | 轮 | The work started by one user message: one or more steps ending when the model requests no tools, a stream fails, or the turn is aborted (`lemma-engine`). | `crates/lemma-engine/src/agent/service.rs`, `crates/lemma-engine/src/agent/turn.rs` |
| **step** | 步骤 | One model request plus the tool calls it requests. | `crates/lemma-engine/src/agent/work.rs` |
| **steer** | steer | Input queued on a running session that interrupts after the active tool call finishes, skipping remaining tool calls of that step and continuing with the new user message. Documentation keeps `steer` in both languages, and the Chinese client button is labeled `插话`. | `crates/lemma-engine/src/agent/send_input.rs`, `crates/lemma-engine/src/agent/transition.rs` |
| **follow-up** | follow-up | Input queued on a running session that starts the next turn automatically right after the active turn finishes. Documentation keeps `follow-up` in both languages, and the Chinese client button is labeled `排队发送`. | `crates/lemma-engine/src/agent/send_input.rs`, `crates/lemma-engine/src/agent/transition.rs` |
| **stop reason** | 停止原因 | Why a generation ended (`stop`, `length`, `tool_use`, or `aborted`); only `tool_use` with at least one tool call starts another step. | `crates/lemma-core/src/message.rs` |
| **context update** | 上下文更新 | The `ContextUpdate` stored on a user message, apart from its text, when dynamic environment values such as the session directories or the date differ from the last ones recorded on the context path. Its `<environment_context>` block is sent to the model as an instruction message when the model has `inline_instructions`, or as a separate text block of the user message otherwise; messages sent to clients omit it. | `crates/lemma-session/src/message.rs` |

## Providers and adapters

| Term | Chinese | Definition | Anchors |
| --- | --- | --- | --- |
| **predefined provider** | 预置服务商 | A vendor compiled into `lemma-provider` from `presets/*.json`, offering a fixed set of one or more endpoints whose settings merge with `providers.json` once changed. Enabling an endpoint of a predefined provider requires an API key in `auth.db`; `ResetProvider` removes the entry from `providers.json` and all keys of the provider from `auth.db`. | `crates/lemma-provider/src/preset.rs`, `crates/lemma-provider/src/stored_provider.rs` |
| **custom provider** | 自定义服务商 | A provider the user creates in `providers.json` with an immutable slug (`[a-z0-9._-]+`), a display name, and one or more endpoints (with optional API keys in `auth.db`), changed through `AddProviderEndpoint` and `RemoveProviderEndpoint`. | `crates/lemma-provider/src/stored_provider.rs` |
| **endpoint** | 端点 | One `ProviderEndpoint` of a provider in a single `ApiFormat`, identified by `<provider id>:<API format>` (at most one per format, in canonical `ApiFormat` order). Each endpoint holds its own enabled flag, base URL, generation path override, models, and API key in `auth.db` under `endpoint:<provider id>:<API format>`. | `crates/lemma-core/src/endpoint_id.rs`, `crates/lemma-core/src/wire/provider.rs` |
| **web provider** | 网页搜索与抓取服务商 | A web search or fetch backend configuration (`native`, `exa`, or `deepseek`) with its enabled flag, optional API key, and ordering in search/fetch fallback chains. | `crates/lemma-provider/src/web_provider_kind.rs` |
| **API format** | API 格式 | The wire protocol of a model request, defined by `lemma_core::ApiFormat` in canonical order: `openai-responses`, `openai-chat-completions`, `anthropic-messages`, and `google-generative-ai`. | `crates/lemma-core/src/api_format.rs` |
| **model feature** | 模型特性 | A format-specific wire parameter (`ParamSpec`) or static capability switch (`CapabilityKey`) declared on a model and resolved with per-turn request options. | `crates/lemma-provider/src/provider_model.rs`, `crates/lemma-core/src/capability_key.rs`, `crates/lemma-core/src/model_param.rs` |
| **parameter catalog** | 参数目录 | `PARAM_CATALOG` in `lemma-core`: the compile-time registry of request parameters supported by each `ApiFormat`, declaring each key's domain template, default, `ParamSurface`, wire path, group, step, vendor scope, and reasoning flag. `validate_and_normalize_params` validates and orders a model's `ParamSpec` list against it, `param_controls` resolves mounted specs with stored session states into controls, and `ListProvidersReply` sends it as `param_catalog`. | `crates/lemma-core/src/param_catalog.rs`, `crates/lemma-core/src/param_catalog_data.rs`, `crates/lemma-core/src/param_controls.rs`, `crates/lemma-core/src/wire/provider_catalog.rs` |
| **model registry** | 模型注册表 | `ModelRegistry` in `lemma-provider`: the model metadata published by the models.dev v2 API, read from a bundled snapshot or the newer `cache/model_registry.json` and refreshed in the background. `NewModels` copies an exactly matching preset model, builds any other listed model from this metadata, and gives the rest the defaults of the API format. | `crates/lemma-provider/src/model_catalog.rs`, `crates/lemma-provider/src/model_registry.rs`, `crates/lemma-provider/src/models_dev.rs`, `crates/lemma-provider/src/published_model.rs` |
| **adapter** | 适配器 | One variant of `ModelAdapter` in `lemma-ai`, translating between canonical requests/events and one vendor wire format. | `crates/lemma-ai/src/model_adapter.rs` |

## Tools

| Term | Chinese | Definition | Anchors |
| --- | --- | --- | --- |
| **session directory** | 会话目录 | A root directory of a session's file and shell tools: one of the canonical directories bound to the session (a host directory or a named workspace `workspaces/<name>`), all of equal rank, or its generated `scratch/<session id>` directory when none is bound. The data directory and everything in it outside `workspaces/<name>` cannot be bound. With several bound directories, file tools require absolute paths and `shell` requires an explicit `workdir`. | `crates/lemma-session/src/session.rs`, `crates/lemma-workspace/src/local_exec_env.rs`, `crates/lemma-workspace/src/host_directory_list.rs` |
| **workspace** | 工作区 | A user-created named directory `workspaces/<name>` under the local data directory, which one or more sessions can bind. Clients manage workspaces through `ListWorkspaces`, `CreateWorkspace`, and `DeleteWorkspace`, which is refused with `WorkspaceInUse` while any session binds the workspace. | `crates/lemma-workspace/src/workspace_service.rs`, `crates/lemma-engine/src/agent/service.rs` |
| **execution environment** | 执行环境 | The chosen shell (`shell`), `PATH` directory list (`extra_path`), and environment variables (`variables`) stored in `environment.json` and accessed through `GetEnvironment` and `UpdateEnvironment`. They apply to `shell` child processes; `<environment_context>` names the shell that runs commands, and model requests omit the directories and variables. When the host lacks `HOME`, commands get the single root directory of the session as a fallback, or `workspaces/` under the data directory when several roots are bound; when the host lacks `TMPDIR`, they get `tmp/` under the data directory. | `crates/lemma-workspace/src/host_shell.rs`, `crates/lemma-workspace/src/local_exec_env.rs`, `crates/lemma-workspace/src/environment_service.rs` |
| **web backend** | 网页搜索与抓取后端 | One web provider's HTTP client in `lemma-tool`; web tools try enabled backends in configured order and fall back on any error. | `crates/lemma-tool/src/web/web_search_backend.rs`, `crates/lemma-tool/src/web/web_fetch_backend.rs` |

## Runtimes and errors

| Term | Chinese | Definition | Anchors |
| --- | --- | --- | --- |
| **engine** | 引擎 | `Engine` in `lemma-engine`: answers `wire` requests and event stream subscriptions over one exclusively locked data directory (`lemma.lock`, `sessions/`, `providers.json`, `auth.db`, `environment.json`, `drafts.json`, `cache/`, `workspaces/`, `scratch/`, `logs/`). | `crates/lemma-engine/src/engine.rs` |
| **session surface** | 会话视图状态 | `SessionSurface` in `lemma-surface`: the state machine shared by the web, desktop, and Android clients that holds the view state of one open session and, without I/O, reduces user actions, engine replies, and event stream batches into turn list changes, step details, the session tree, and effects whose results the client reports by ticket. | `crates/lemma-surface/src/session_surface.rs` |
| **session list stream** | 会话列表流 | The frames of a `WatchSessions` watch: the complete session list first, then the sessions changed or deleted since the previous frame. The engine publishes them from `SessionTable`, and each client reduces them with `SessionList`. | `crates/lemma-engine/src/agent/session_table.rs`, `crates/lemma-surface/src/session_list.rs` |
| **event cursor** | 事件游标 | The `(epoch, after_seq)` pair sent in `WatchSessionRequest` to resume a session's `WatchSession` stream. `epoch` (`>= 1`) changes whenever a session leaves memory (`0` skips the epoch check), and `seq` increases monotonically from `1` within an epoch (`after_seq: 0` replays from the start of the active or retained latest run). When a cursor is stale, lands inside omitted tool output, or lags past tool-output retention, the engine emits `SessionFrame::Reset` so the client reloads the session messages. | `crates/lemma-core/src/wire/watch_request.rs`, `crates/lemma-core/src/wire/watch_frame.rs`, `crates/lemma-engine/src/agent/session_watch.rs` |
| **session control** | 会话控制权 | The right of one client connection to change a session, which each connection sees as `Yours`, `Free`, or `Elsewhere`. `TakeControl` takes it from any other connection, and `ReleaseControl` or closing the connection frees it. Other clients show the live draft in a locked composer and can still stop the run with `AbortSession`. | `crates/lemma-engine/src/agent/session_table.rs`, `crates/lemma-surface/src/composer_control.rs` |
| **failure** | 失败 | The `Failure` type in `lemma-core`, returned with every engine error: its `FailureReason` selects the localized text in `i18n/messages/failure.yaml`, with `InvalidFields` listing the field violations of the request, and its `detail` carries the raw English diagnostic. | `crates/lemma-core/src/failure.rs` |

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
| workspace | workspace | | Keep Cargo/npm `workspace` in English; translate `workspaces/<name>` as 工作区 |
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
| endpoint | 端点 | 接入点、终结点 | |
| hairline | 细线 | 发丝线 | |
| LLM | 大模型 | | |
| model feature | 模型特性 | 模型能力、模型功能 | |
| overlay | 浮层 | 覆盖层 | |
| pair | 配对 | | Bilingual Markdown file group |
| palette | 色板 | 调色板 | |
| predefined provider | 预置服务商 | 预定义、内置服务商、内置 provider、预定义 provider | |
| primitive | 原语 | | Base UI primitive |
| provider | 服务商 | 供应商、提供商 | |
| proxy | 代理服务器 | | Network proxy between Lemma and a provider |
| session | 会话 | 对话 | |
| session list stream | 会话列表流 | 会话目录流 | |
| shell | 终端 | | The `shell` tool, and the host program that runs its commands, such as `pwsh` or `bash` |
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
