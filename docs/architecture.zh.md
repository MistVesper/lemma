# Lemma 架构

[English](architecture.md) | 中文

修改 `crates/` 下的任何内容之前先读本文。术语以[术语表](glossary/README.zh.md)为准；单个 crate 的契约（含多步骤循环、会话事件流监听、steer/follow-up 队列、工具路径限制、网页搜索与抓取回退顺序以及预置服务商合并与重置）写在对应 crate 的 `//!` 与 `///` 文档注释中。

## Crate 分层

| 层 | Crate | 职责 |
| --- | --- | --- |
| 契约 | `lemma-core` | 规范消息追踪类型、`Failure` 类型、代数模型参数目录及客户端共用的请求参数与网页搜索模式规则，以及客户端与引擎交换的 `wire` 类型 |
| 视图状态 | `lemma-surface` | 单个已打开会话的视图状态：以零 I/O 方式将用户操作、引擎应答与订阅帧归约为轮次列表、步骤详情、会话树、词元用量，以及由客户端执行的调用与订阅；由 `WatchSessions` 帧归约出的会话列表；另含模型选择、模型或服务商的厂商识别与订阅重连延迟 |
| 基础设施 | `lemma-fs` | 以原子替换方式写入的 JSON 文件与数据目录独占锁 |
| 基础设施 | `lemma-http` | HTTP 传输及其超时、服务器发送事件（SSE）分帧、将传输错误归类为 `Failure`，以及凭据脱敏 |
| 领域 | `lemma-ai` | 四种 API 格式的厂商线上格式适配器、将模型参数解析为请求字段，以及模型列举 |
| 领域 | `lemma-provider` | 存于 `providers.json` 的模型服务商与网页搜索与抓取服务商设置及可选的默认模型、存于 `auth.db` 的上述服务商 API 密钥、编译期写入且每个 API 格式对应一个端点的厂商预置、提供新模型元数据的 `ModelRegistry`（随构建内置、缓存于 `cache/model_registry.json` 并在后台刷新），以及连接检查 |
| 领域 | `lemma-session` | 只增不改的 JSONL 会话树、内存会话列表、存于 `drafts.json` 的草稿，以及存于 `session_settings.json` 的各会话所选模型与请求设置 |
| 领域 | `lemma-workspace` | 命名工作区目录 `workspaces/` 与按会话生成的 `scratch/` 目录、绑定目录的规范化、宿主机目录列举、终端检测、`environment.json`，以及受路径限制的文件访问与注入执行环境、可取消的 `shell` 子进程 |
| 领域 | `lemma-tool` | 工具接口与注册表、在 `lemma-workspace` 中执行的文件与 `shell` 工具，以及网页搜索与抓取工具及其后端 |
| 引擎 | `lemma-engine` | 智能体会话运行（`send_input`、`watch_session_frames`、`watch_sessions`、`abort_session`，每个会话由一个状态机驱动）、steer/follow-up 队列、记录已列出会话及其控制连接的 `SessionTable`、应答 `wire` 请求的 `Engine::call` 与 `Engine::watch`，以及供以 JSON 行通信的客户端使用的 `ClientConnection` |
| 宿主 | `lemma-daemon`、`lemma-napi`、`lemma-uniffi` | 守护进程二进制、Electron Node-API addon 与 Android UniFFI 门面 |
| 工具 | `lemma-uniffi-bindgen` | 供 `:android-native` 使用的独立 UniFFI Kotlin 绑定生成器 |

[`architecture-rules.ts`](../scripts/repo-check/architecture-rules.ts) 强制扁平 crate 布局、crate 之间的精确依赖（`CRATE_DAG`，一个同时约束开发依赖与构建依赖的无环图）、可使用 `reqwest`、`rusqlite`、`scraper`、`libc` 与 `windows-sys` 的 crate（`EXTERNAL_OWNERS`），以及需编译为 WebAssembly 的 crate 的依赖（`PURE_CRATES`）（[crates/AGENTS.md](../crates/AGENTS.md)）。[`verify-architecture.ts`](../scripts/repo-check/verify-architecture.ts) 还强制检查 `PURE_CRATES` 中公开类型成对派生 `ts-rs` 与 UniFFI（[`contract-derive-parity.ts`](../scripts/repo-check/contract-derive-parity.ts)，单侧例外列于 `TS_ONLY_CONTRACTS`），以及无状态 WASM 与 UniFFI surface 导出一致性（[`surface-export-parity.ts`](../scripts/repo-check/surface-export-parity.ts)）。

三端共享的会话视图状态与会话列表归约放在 `crates/lemma-surface`，该 crate 不执行任何 I/O。输入框缓冲区、输入法合成（IME）、布局、导航、会话列表分组、本地化文案拼接与单端特有行为留在客户端（`web/`、`desktop/`、`android-native/`）。三端共享的领域状态、持久化、传输契约以及模型与工具执行逻辑放入 `crates/` 下的其他共享 crate。

每个客户端都在自身进程内运行 `lemma-surface`，持有一个 `SessionList`，并为每个已打开的会话持有一个 `SessionSurface`，执行 `SessionSurface` 返回的调用与订阅，并以该调用或订阅的票据回报结果。对尚未落定的流式工具输出，该 crate 只保留首尾各 32 KiB，并以一行文字标明其间省略的字节数。客户端通过两种绑定调用该 crate：

- **网页端与桌面端**：[`gen-wire.ts`](../scripts/wire/gen-wire.ts) 运行 `export-wire` 生成 `web/src/gen/wire/` 中的类型，运行 `export-surface` 生成 `web/src/gen/surface/` 中的类型，后者从 `wire/` 导入共用类型；随后以 `wasm32-unknown-unknown` 为 target 将该 crate 编译为 `web/src/gen/surface.wasm`，模块含有任何外部导入时即失败。`web/src/surface/` 调用该模块的 C ABI 函数，经其线性内存交换 JSON。桌面端页面从 `app://lemma` 获取该模块，因此 `app` 协议在注册时启用了 `supportFetchAPI`。
- **Android**：应用直接调用 `lemma-uniffi` 的 `SessionSurface` 与 `SessionList` 对象；UniFFI 将 `lemma-surface` 的类型生成到 Kotlin 包 `io.github.mistvesper.lemma.surface`。

## 运行时

| 运行时 | 宿主 | 存储 | 工具 |
| --- | --- | --- | --- |
| 守护进程 | `lemma-daemon`（默认监听 `127.0.0.1:1025`，托管内嵌 `web/dist` 与 `/rpc` WebSocket） | `<LEMMA_DATA_DIR>/`（`lemma.lock`、`sessions/`、`providers.json`、`auth.db`、`environment.json`、`drafts.json`、`session_settings.json`、`cache/`、`workspaces/`、`scratch/`、`logs/`） | 绑定的宿主机目录与命名工作区，或每会话独立的 `scratch/` 目录 |
| 桌面端 | Electron utility process 中的 `lemma-napi`，不监听任何网络端口（[desktop/AGENTS.md](../desktop/AGENTS.md)） | `<userData>/`（`lemma.lock`、`sessions/`、`providers.json`、`auth.db`、`environment.json`、`drafts.json`、`session_settings.json`、`cache/`、`workspaces/`、`scratch/`、`logs/`） | 绑定的宿主机目录与命名工作区，或每会话独立的 `scratch/` 目录 |
| Android | 应用进程中的 `lemma-uniffi`，不监听任何网络端口（[android-native/AGENTS.md](../android-native/AGENTS.md)） | `<filesDir>/`（`lemma.lock`、`sessions/`、`providers.json`、`auth.db`、`environment.json`、`drafts.json`、`session_settings.json`、`cache/`、`workspaces/`、`scratch/`、`logs/`） | 绑定的宿主机目录与命名工作区，或每会话独立的 `scratch/` 目录 |

三种宿主共用同一套独占加锁的数据目录布局：`lemma.lock`（单进程操作系统文件锁）、`sessions/`（只增不改的 `.jsonl` 会话日志）、`providers.json`（模型服务商、网页搜索与抓取服务商与可选的默认模型）、`auth.db`（上述服务商的 API 密钥）、`environment.json`（`shell` 工具的设置）、`drafts.json`（输入框草稿）、`session_settings.json`（各会话及尚未创建的会话的所选模型与请求设置）、`cache/model_registry.json`（最近一次取自 models.dev 的模型注册表）、`workspaces/`（用户创建的命名沙盒工作区）、`scratch/`（每个未绑定目录的会话各有一个自动生成的目录，随会话一并删除）与 `logs/`（拿到目录锁后按天写入的引擎日志 `lemma.<date>.log`、桌面端主进程日志 `desktop.<date>.log` 与 Android 崩溃日志 `crash.<date>.log`，每类只保留最新 7 个文件）；备份时须同时保留 `sessions/`、`providers.json`、`auth.db`、`environment.json`、`drafts.json`、`session_settings.json` 与 `workspaces/`；`cache/` 可由引擎重建，无需纳入备份。

## 传输层契约

- **传输类型**：[`lemma_core::wire`](../crates/lemma-core/src/wire.rs) 以 Rust 类型定义引擎与客户端之间的契约：`Request` 由同名的 `Reply` 变体应答，`WatchRequest` 由 `WatchFrame` 流应答。`ts-rs` 将这些类型导出为网页端与桌面端使用的 TypeScript 类型（`scripts/wire/gen-wire.ts` 写入 Git 忽略的 `web/src/gen/wire/`），UniFFI 将其导出为 `:android-native` 使用的 Kotlin 类型。
- **失败分类**：引擎拒绝的每个调用或订阅都返回一个 `Failure`：其 `FailureReason` 选择本地化文案（[i18n/README.zh.md](../i18n/README.zh.md#失败文案键)），其中 `InvalidFields` 列出请求的各项 `FieldViolation`；其 `detail` 存放原始英文诊断信息，原因已足够说明时为空。用户无法自行解决的错误以 `Internal` 为原因。`lemma-ai` 依据 HTTP 状态码与各格式的协议错误字段把每个服务商失败归类为 `Failure`，其 `detail` 中的 API 密钥与 URL 凭据经脱敏，且长度截断至 8 KiB；失败的轮次把同一个 `Failure` 存入其回复消息并以携带它的 `TurnError` 结束，连接检查与模型拉取则将它作为该次调用的失败返回。
- **会话输入与事件流**：`SendInput` 同步校验请求并启动会话运行（返回前已将用户消息追加到会话日志），或排入 `steer` / `follow-up` 输入；在无标题会话上启动一轮时，初始标题取自该用户消息的首个非空白行，并在同一次追加中写入；`WatchSession` 按 `(epoch, after_seq)` 游标合并推送带序号的 `SessionEvent` 批次（传递终止性的 `TurnDone`、`TurnAborted` 或 `TurnError` 事件与该次运行的 `TurnOutcome`；游标过期或没有可重放的事件时发送 `SessionFrame::Reset`，客户端据此重新加载会话）。
- **会话列表流**：`WatchSessions` 由引擎的 `SessionTable` 推送会话列表。首帧置 `reset` 并包含全部会话；后续每帧包含自上一帧以来变更的会话与已删除会话的 id。每个会话行带有标题、当前叶子、绑定目录、运行中的轮、最近一次已结束的运行、控制权状态与草稿。会话创建、消息、当前叶子切换与绑定目录更新会更新 `updated_at`，列表按该值排序；重命名与消息标签不改变 `updated_at`，为消息设置标签时会重新推送未变化的会话行，没有控制权的客户端据此重新加载消息。`lemma-surface` 的 `SessionList` 将这些帧归约为按最近更新排序的行，并标记正在运行的会话，以及在会话未打开期间运行完成或失败的会话。
- **会话控制权与共享草稿**：一个会话至多由一个连接控制，各连接看到的控制权状态为 `Yours`、`Free` 或 `Elsewhere`。创建会话，或读取空闲会话的消息、变更空闲会话时，即取得控制权；`TakeControl` 从任何其他连接取得控制权；`ReleaseControl` 与关闭连接会释放控制权。变更由其他连接控制的会话时，请求以 `SessionControlledElsewhere` 失败；任何连接都可用 `AbortSession` 停止运行。没有控制权的客户端锁定输入框面板并同步显示草稿：控制方客户端以 `SetDraft` 将草稿存入 `drafts.json`，再由 `WatchSessions` 推送；点击锁定的输入框面板会发送 `TakeControl`。
- **词元用量**：每条回复存储服务商报告的 `Usage`：`input` 与 `output`，以及服务商报告时才有的 `cache_read`、`cache_write`（均为 `input` 的一部分）与 `reasoning`（`output` 的一部分）。`lemma-surface` 将其按轮汇总到 `TurnView`，按会话汇总到 `SurfaceStatus`。
- **客户端连接**：每个宿主打开一个 `Engine`，并通过 `Engine::call` 与 `Engine::watch` 向其传递 `wire` 请求。网页端与桌面端经由 `ClientConnection` 使用这两个入口：它以 JSON 行（客户端发送 `ClientFrame`，引擎发送 `ServerFrame`）承载并发的调用与订阅，以客户端选定的 id 区分，每收到一次 `pull` 发送一个订阅批次，并合并其间的事件。关闭连接会结束其订阅与访问网络的调用，并释放其控制的会话；已开始且只涉及本地文件的调用仍会完成。Android 使用的直接调用统一视为一个连接。
- **传输通道**：每个宿主通过各自的通道承载 `wire` 请求：
  - **守护进程**：`lemma-daemon` 将每个 JSON 行作为无鉴权的 `/rpc` WebSocket 上的一条文本消息传输。整个应用（含网页端构建产物）仅响应 `Host` 为 `localhost`、`.localhost` 子域名或回环 IP 地址的请求，以防 DNS 重绑定。`/rpc` 还会拒绝 `Origin` 与请求所指主机和端口不一致的请求，使其他源的页面无法连接；不带 `Origin` 的请求来自非浏览器客户端，予以接受。被拒绝的请求收到 `403 Forbidden`。
  - **桌面端**：Electron 主进程将 `MessageChannelMain` 的两端分别交给应用页面与引擎所在的 utility process，每条端口消息是传给 `lemma-napi` 的一个 JSON 行。
  - **Android**：应用在自身进程内通过 UniFFI 调用 `lemma-uniffi`，直接交换生成的 Kotlin 类型。

## 会话目录与上下文

- **绑定目录**：一个会话可绑定零个、一个或多个目录，各目录地位相同，每个目录可以是宿主机目录或命名工作区。`CreateSession` 与 `SetSessionDirectories` 存储其规范路径（经排序与去重），并以 `DataDirForbidden` 拒绝数据目录及其中 `workspaces/<name>` 以外的任何目录；会话运行期间，`SetSessionDirectories` 还会以 `SessionBusy` 失败。会话日志在头部保存最初的目录列表，每次替换追加一条 `SessionEntry::Directories` 记录。`ListDirectories` 为客户端的目录选择器列举宿主机目录，结果不含数据目录，在 Windows 上也不含隐藏目录与系统目录。
- **命名工作区**：工作区是用户创建的目录 `workspaces/<name>`，可由一个或多个会话绑定。`ListWorkspaces` 列出工作区，`CreateWorkspace` 创建工作区，`DeleteWorkspace` 删除工作区；仍有会话绑定该工作区时，删除以 `WorkspaceInUse` 失败，工作区不存在时以 `WorkspaceNotFound` 失败。
- **工具路径限制**：文件路径与 `shell` 命令的起始目录必须位于某个绑定目录内；会话的 `directories` 列表为空时，必须位于自动生成的 `scratch/<session id>` 内。只有一个根目录时，相对路径与省略的 `workdir` 以该目录为基准解析；有多个根目录时，文件工具要求绝对路径，`shell` 要求以绝对路径传入 `workdir`。即使某个绑定目录包含数据目录，数据目录的其余部分仍会被拒绝访问。命令启动后不受该限制约束。
- **执行环境**：`environment.json` 存储所选终端（`shell`）、目录列表（`extra_path`）与环境变量（`variables`），客户端以 `GetEnvironment` 读取、以 `UpdateEnvironment` 修改。`lemma-workspace` 在每个进程中检测一次宿主机已安装的终端，并按固定优先级排列；未选择终端或所选终端已卸载时，命令在列表的第一个终端中执行。它仅对 `shell` 子进程将 `extra_path` 前置到 `PATH` 并设置 `variables`。宿主机缺少 `HOME` 时，回退值为会话的唯一根目录，绑定多个根目录时为 `<data_dir>/workspaces`；宿主机缺少 `TMPDIR` 时，回退值为 `<data_dir>/tmp`。`<environment_context>` 写明执行命令的终端标识，模型请求不包含 `extra_path` 与 `variables`。
- **上下文更新**：系统提示词是静态的。每轮开始时，引擎将可能变化的环境值（目录、操作系统、终端、日期与时区）与上下文路径上最近一次记录的值比较，仅在尚无记录或某个值不同时，才在用户消息上存储 `ContextUpdate`。该更新独立于用户文本，且不包含在 `wire` 消息中。对具备 `inline_instructions` 的模型，适配器将其 `<environment_context>` 块作为 developer 或 system 指令发送；对其他模型，则作为用户消息中独立的文本块发送。

## 持久化

- **只增不改的 JSONL 会话树与内存会话列表**：`lemma-session` 将每个会话存储为只增不改的 `sessions/<session id>.jsonl` 日志（仅写入已落定的消息与元数据，不写流式占位数据），并在启动时读取全部日志，在内存中列出会话（截断残缺尾部字节，将损坏日志与头部版本不同的日志改名隔离并记录一条错误日志，跳过无法读取的日志）；`lemma-engine` 是每个会话唯一的写入者与校验者：在按会话的单一锁内先将日志截断到最后一条有效记录，以一次写入和一次同步追加一批记录，再将其应用到内存中的会话树、更新会话列表并发布事件，因此追加失败时三者均不改变，已开始的变更在请求被丢弃后仍会完成；会话在首次使用时从日志读入，在没有运行、监听者或调用使用它时离开内存，但已结束且尚无人监听过的运行会保留到首个监听者离开；分支在 `Root` 或更早一轮边界下追加节点而不改写历史，模型请求只折叠从根到叶子的上下文路径，省略兄弟分支、未获回应的工具调用以及仅面向 UI 的工具 `details`。
- **以原子替换方式写入的 JSON 文件**：`providers.json`、`environment.json`、`drafts.json` 与 `session_settings.json` 先写入同目录下的临时文件（在 Unix 上仅所有者可访问）并同步到磁盘，再改名覆盖目标文件；每次更新从读取当前值到替换文件始终持有同一把锁，最后才更改内存，因此写入失败时内存保持不变。文件无法解析时，启动失败，错误信息指明该文件，文件保持原样。模型注册表的缓存适用下文单独说明的规则。
- **API 密钥更新**：`ProviderService` 以同一把锁覆盖对 `providers.json` 与 `auth.db` 的每次读取与更新。每次更新先以一个立即（immediate）SQLite 事务将更改的全部密钥写入 `auth.db`，再替换 `providers.json`，最后更改内存；`providers.json` 无法写入时，以第二个事务在 `auth.db` 中恢复全部原密钥。`auth.db` 无法打开或读取时，启动失败，错误信息指明该文件，文件内容保持原样。
- **会话删除**：删除会话时先拒绝新的输入并中止其运行，再依次删除其草稿、已保存的所选模型与请求设置、`scratch/<session id>` 目录（如有）与日志；某一步失败时会话仍在列表中且可继续使用，再次删除即可完成。绑定目录与 `workspaces/` 中的命名工作区会保留。
- **解耦的服务商引用**：回复消息记录生成它的 `endpoint_id`（`<provider id>:<API format>`）与 `model`，因此删除服务商或端点后，历史会话与消息保持完整。仅当消息的 `endpoint_id` 与 `model` 均与当前请求相同时，模型请求才包含该消息中推理与工具调用的格式专属回放数据。
- **服务商设置与 API 密钥**：预置服务商与网页搜索与抓取服务商在编译期写入 `lemma-provider`，`providers.json` 存储自定义服务商、设置已更改的预置服务商与网页搜索与抓取服务商（首次更改时将预置设置复制到新条目中），以及新会话可选的默认模型。`providers.json` 不含 API 密钥：`auth.db` 以明文为模型服务商的每个端点（`endpoint:<provider id>:<API format>`）和每个网页搜索与抓取服务商（`web:<kind>`）各存储一个密钥，该文件是本地 SQLite 文件，在 Unix 上仅所有者可访问（权限 `0600`）；服务商相关应答以明文将密钥返回本地客户端。`auth.db` 在首次设置密钥时创建，通过 SQLite `secure_delete` 将删除或覆盖的密钥清零，且两次更新之间不保留附属文件。
- **多格式服务商**：服务商支持的每个 API 格式对应一个端点，按 `ApiFormat` 的规范顺序排列，各有启用状态、接口地址、请求路径覆盖、模型与 API 密钥。预置服务商的端点与其预置完全一致，`providers.json` 未存储的端点采用预置设置，启用端点需要其 API 密钥；`ResetProvider` 从 `providers.json` 删除该服务商的条目，并从 `auth.db` 删除其全部密钥。`AddProviderEndpoint` 与 `RemoveProviderEndpoint` 增删自定义服务商的端点，自定义服务商至少保留一个端点。
- **新模型的元数据**：预置在相同 API 格式与主机下收录某个模型 id 时，`NewModels` 直接复制该预置模型；其他模型按 `ModelRegistry` 构建；注册表未收录该 id 时，采用 API 格式的默认值，`context_window` 保持未设置（`None`）。该请求只读取本地数据，不触发下载。
- **模型注册表缓存**：`lemma-provider` 内置 models.dev v2 API 的快照，并在该快照与 `cache/model_registry.json` 中采用较新的一份。引擎在打开时于后台刷新注册表，成功后间隔两小时、失败后间隔十分钟再次刷新，请求携带已存储的 `ETag`，注册表未变化时服务器应答 `304 Not Modified`，此时不写入磁盘；下载到有变化的注册表时以原子替换方式写入缓存，刷新失败时保留当前注册表。缓存无法读取或解析，或其 schema 版本或来源不符、`ETag` 无效时，引擎记录日志并改用内置快照；`providers.json` 无法解析时则启动失败。关闭引擎时取消进行中的下载，并等待已开始的缓存写入完成，再释放 `lemma.lock`。
