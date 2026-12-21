# Lemma Architecture

English | [中文](architecture.zh.md)

Read this before changing anything under `crates/`. Terms follow the [glossary](glossary/README.md); single-crate contracts (including the turn step loop, session event watching, steer/follow-up queueing, tool confinement, web fallback, and provider preset seeding and reset) live in each crate's `//!` and `///` doc comments.

## Crate layers

| Layer | Crates | Responsibility |
| --- | --- | --- |
| Contracts | `lemma-proto`, `lemma-core` | Protobuf message types generated from `proto/` (no RPC runtime); canonical trace types, algebraic model parameter catalog, and adapter traits |
| Persistence | `lemma-store` | SQLite setup and migrations, append-only JSONL session trees and index, provider/model catalog with compiled presets and context windows for new models looked up in a day-long in-memory cache of models.dev, and AES-256-GCM API-key sealing |
| Execution | `lemma-exec` | Vendor wire adapters, HTTP transport, the models.dev registry download, web backends, and cancellable file, shell, and web tool execution |
| Engine | `lemma-engine` | Agent session runs (`send_input`, `watch_session`, `watch_session_statuses`, `abort_session`), resident session tree cache, steer/follow-up queues, ConnectRPC service stubs generated over `lemma-proto` messages, router, and coded business errors, and loopback server |
| Hosts | `lemma-daemon`, `lemma-napi`, `lemma-uniffi` | Daemon binary, Electron Node-API addon, and Android UniFFI facade |

[`architecture-rules.ts`](../scripts/repo-check/architecture-rules.ts) enforces flat crate layout, downward-only layer dependencies and `sqlx` isolation in `lemma-store` across normal, dev, build, and target dependency sections, and SQL table ownership ([crates/AGENTS.md](../crates/AGENTS.md)).

Keep presentation state, UI orchestration, and single-client behavior in the clients (`web/`, `desktop/`, `mobile/`); place only domain state, persistence, wire contracts, and model or tool execution shared across all three clients in the shared crates under `crates/`.

## Runtimes

| Runtime | Host | Storage | Tools |
| --- | --- | --- | --- |
| Daemon | `lemma-daemon` (`127.0.0.1:1025` by default; serves embedded `web/dist`) | `<LEMMA_DATA_DIR>/` (`lemma.lock`, `sessions/`, `lemma.db`, `secrets.json`, `workspaces/`, `logs/`) | bound directory or per-session workspace |
| Desktop | `lemma-napi` loopback HTTP server in Electron's utility process ([desktop/AGENTS.md](../desktop/AGENTS.md)) | `<userData>/` (`lemma.lock`, `sessions/`, `lemma.db`, `secrets.json`, `workspaces/`, `logs/`) | bound directory or per-session workspace |
| Android | `lemma-uniffi` loopback HTTP server via OkHttp ([mobile/AGENTS.md](../mobile/AGENTS.md)) | `<filesDir>/` (`lemma.lock`, `sessions/`, `lemma.db`, `secrets.json`, `workspaces/`, `logs/`) | per-session workspace |

All three hosts share one exclusively locked data-directory layout: `lemma.lock` (single-process OS file lock), `sessions/` (append-only `.jsonl` session logs), `lemma.db` (SQLite in WAL mode with foreign keys holding providers, composer drafts deleted with their sessions, and the incrementally synchronized `session_index`), `secrets.json` (generated on first run with `secret_key` for AES-256-GCM sealing), `workspaces/`, and `logs/` (daily `lemma.<date>.log` engine logs opened once the lock is held, `desktop.<date>.log` desktop main-process logs, and `crash.<date>.log` Android crash logs, each kept to its newest seven files); keep `sessions/`, `lemma.db`, and `secrets.json` together in backups.

## Contracts across the wire

- **Wire schema and error classification:** `proto/lemma/v1` ([proto/AGENTS.md](../proto/AGENTS.md)) defines the services, `ParamSpec` model parameter metadata, and a structured `Failure` (`errors.proto`) attached as the single detail of every error: its kind equals the Connect code, its reason selects the localized text, and its `detail` carries the raw English diagnostic, masked and capped at 8 KiB; internal errors carry `Internal.REASON_GENERAL` with that diagnostic. `lemma-exec` classifies every provider failure into a `Failure` from the HTTP status and the format's protocol error fields; a failed turn stores that same `Failure` on its reply message and ends with it in `TurnError`, and connection checks and model fetches return it as the RPC error.
- **Session input and event streams:** `AgentService.SendInput` validates requests synchronously and either starts a session run, appending its user message to the session log before returning, or enqueues `steer` / `follow-up` input; `AgentService.WatchSession` streams coalesced batches of sequenced `SessionEvent`s keyed by `(epoch, after_seq)` (setting `reset` when a cursor is stale and delivering terminal `TurnOutcome` / `turn_error` updates); `AgentService.WatchSessionStatuses` streams live session status changes across sessions.
- **Transport:** ConnectRPC handlers serve local loopback HTTP across all hosts: `lemma-daemon` serves unauthenticated loopback requests and answers only requests whose `Host` is `localhost`, a `.localhost` subdomain, or a loopback IP address so DNS rebinding cannot reach it; `lemma-napi` and `lemma-uniffi` host `LoopbackServer` on `127.0.0.1:<port>` enforcing both loopback `Host` verification and a per-launch 256-bit Bearer token.

## Persistence

- **Append-only JSONL session trees and incremental index:** `lemma-store` stores each session as an append-only `sessions/<session id>.jsonl` log of settled messages and metadata (writing no streaming placeholders) and incrementally synchronizes `session_index` in `lemma.db` on startup (truncating torn trailing bytes, quarantining corrupt logs with an error log entry, and skipping logs it cannot read or repair while keeping their index rows); `lemma-engine` is the single writer and validator of each session: under one per-session lock it appends to the log and syncs the appended data to disk, then applies the entry to the resident in-memory tree, then updates `session_index` on a best-effort basis that the next startup synchronization repairs; branching appends under `Root` or an earlier turn boundary without rewriting history, and model requests fold only the root-to-leaf context path while omitting sibling branches, unanswered tool calls, and UI-only tool `details`.
- **Decoupled provider references:** message entries record `provider_id` without a foreign key so deleting a provider preserves historical sessions and messages.
- **Predefined seeding and key sealing:** predefined providers and web providers are compiled into `lemma-store` from built-in presets and seeded once during engine startup (`seed_defaults`), and `ProviderService` seals every nonempty API key with AES-256-GCM under a key derived from `secret_key` in `secrets.json`.
