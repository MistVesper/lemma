# Lemma Architecture

English | [中文](architecture.zh.md)

Read this before changing anything under `crates/`. Terms follow the [glossary](glossary/README.md); single-crate contracts (including the turn step loop, session event watching, steer/follow-up queueing, tool confinement, web fallback, and provider preset seeding and reset) live in each crate's `//!` and `///` doc comments.

## Crate layers

| Layer | Crates | Responsibility |
| --- | --- | --- |
| Contracts | `lemma-core` | Canonical trace types, the `Failure` type, algebraic model parameter catalog, adapter traits, and the `wire` types clients exchange with the engine |
| Persistence | `lemma-store` | append-only JSONL session trees and the in-memory session list, atomically replaced JSON files for providers and drafts, and provider/model catalog with compiled presets and context windows for new models looked up in a day-long in-memory cache of models.dev |
| Execution | `lemma-exec` | Vendor wire adapters, HTTP transport, the models.dev registry download, web backends, and cancellable file, shell, and web tool execution |
| Engine | `lemma-engine` | Agent session runs (`send_input`, `watch_session_frames`, `watch_session_statuses`, `abort_session`) with one state machine per session and steer/follow-up queues, `Engine::call` and `Engine::watch` answering `wire` requests, and `ClientConnection` for clients that exchange JSON lines |
| Hosts | `lemma-daemon`, `lemma-napi`, `lemma-uniffi` | Daemon binary, Electron Node-API addon, and Android UniFFI facade |

[`architecture-rules.ts`](../scripts/repo-check/architecture-rules.ts) enforces flat crate layout and downward-only layer dependencies across normal, dev, build, and target dependency sections ([crates/AGENTS.md](../crates/AGENTS.md)).

Keep presentation state, UI orchestration, and single-client behavior in the clients (`web/`, `desktop/`, `mobile/`); place only domain state, persistence, wire contracts, and model or tool execution shared across all three clients in the shared crates under `crates/`.

## Runtimes

| Runtime | Host | Storage | Tools |
| --- | --- | --- | --- |
| Daemon | `lemma-daemon` (`127.0.0.1:1025` by default; serves embedded `web/dist` and the `/rpc` WebSocket) | `<LEMMA_DATA_DIR>/` (`lemma.lock`, `sessions/`, `providers.json`, `drafts.json`, `workspaces/`, `logs/`) | bound directory or per-session workspace |
| Desktop | `lemma-napi` in Electron's utility process, listening on no network port ([desktop/AGENTS.md](../desktop/AGENTS.md)) | `<userData>/` (`lemma.lock`, `sessions/`, `providers.json`, `drafts.json`, `workspaces/`, `logs/`) | bound directory or per-session workspace |
| Android | `lemma-uniffi` in the app process, listening on no network port ([mobile/AGENTS.md](../mobile/AGENTS.md)) | `<filesDir>/` (`lemma.lock`, `sessions/`, `providers.json`, `drafts.json`, `workspaces/`, `logs/`) | per-session workspace |

All three hosts share one exclusively locked data-directory layout: `lemma.lock` (single-process OS file lock), `sessions/` (append-only `.jsonl` session logs), `providers.json` (model and web providers with their API keys), `drafts.json` (composer drafts), `workspaces/` (one generated directory per session without a bound directory, kept when its session is deleted), and `logs/` (daily `lemma.<date>.log` engine logs opened once the lock is held, `desktop.<date>.log` desktop main-process logs, and `crash.<date>.log` Android crash logs, each kept to its newest seven files); keep `sessions/`, `providers.json`, and `drafts.json` together in backups.

## Contracts across the wire

- **Wire types:** [`lemma_core::wire`](../crates/lemma-core/src/wire.rs) defines the contracts between the engine and its clients as Rust types: a `Request` is answered by the `Reply` variant of the same name, and a `WatchRequest` by a stream of `WatchFrame`s. `ts-rs` exports them as TypeScript types for the web and desktop clients (`scripts/wire/gen-wire.ts` writes the Git-ignored `web/src/gen/wire/`), and UniFFI exports them as Kotlin types for `:mobile:shared`.
- **Failure classification:** every call or watch the engine rejects returns one `Failure`: its `FailureReason` selects the localized text ([i18n/README.md](../i18n/README.md#failure-keys)), with `InvalidFields` listing the `FieldViolation`s of the request, and its `detail` carries the raw English diagnostic, empty when the reason says everything. Errors no user can fix have the reason `Internal`. `lemma-exec` classifies every provider failure into a `Failure` from the HTTP status and the format's protocol error fields, with the API key and URL credentials masked in its `detail` and the `detail` capped at 8 KiB; a failed turn stores that same `Failure` on its reply message and ends with it in `TurnError`, and connection checks and model fetches return it as the failure of the call.
- **Session input and event streams:** `SendInput` validates requests synchronously and either starts a session run, appending its user message to the session log before returning, or enqueues `steer` / `follow-up` input; `WatchSession` streams coalesced batches of sequenced `SessionEvent`s keyed by `(epoch, after_seq)` (delivering the terminal `TurnDone`, `TurnAborted`, or `TurnError` event with the `TurnOutcome` of the run, and setting `reset` when a cursor is stale or no event is left to replay, on which the client reloads the session); `WatchSessionStatuses` streams a full snapshot and then live session status changes across sessions.
- **Client connections:** every host opens one `Engine` and passes it `wire` requests through `Engine::call` and `Engine::watch`. Web and desktop clients reach both through a `ClientConnection`, which carries concurrent calls and watches as JSON lines (`ClientFrame` from the client, `ServerFrame` from the engine) under ids the client chooses and sends one watch batch per `pull`, merging events in between. Closing the connection ends its watches and network calls; a started call that touches only local files still finishes.
- **Transport:** each host carries `wire` requests over its own channel:
  - **Daemon:** `lemma-daemon` carries each JSON line as one text message of the unauthenticated `/rpc` WebSocket. The whole application, including the web build, answers only requests whose `Host` is `localhost`, a `.localhost` subdomain, or a loopback IP address, so DNS rebinding cannot reach it. `/rpc` also refuses a request whose `Origin` differs from the host and port it addresses, so a page of another origin cannot connect; a request without `Origin` comes from a client that is not a browser and is accepted. Refused requests get `403 Forbidden`.
  - **Desktop:** Electron's main process hands the two ends of a `MessageChannelMain` to the app page and the engine's utility process, where each port message is one JSON line passed to `lemma-napi`.
  - **Android:** the app calls `lemma-uniffi` in its own process through UniFFI, exchanging the generated Kotlin types directly.

## Persistence

- **Append-only JSONL session trees and in-memory session list:** `lemma-store` stores each session as an append-only `sessions/<session id>.jsonl` log of settled messages and metadata (writing no streaming placeholders) and reads every log at startup to list the sessions in memory (truncating torn trailing bytes, renaming corrupt logs and logs with another header version aside with an error log entry, and skipping logs it cannot read); `lemma-engine` is the single writer and validator of each session: under one per-session lock it cuts the log to its last good record, appends a batch of records with one write and one sync, then applies them to the in-memory tree, updates the session list, and publishes events, so a failed append changes none of them, and a change that has started finishes even when its request is dropped; a session is read from its log on first use and leaves memory once no run, watcher, or call uses it, except that a finished run nobody has watched stays until its first watcher leaves; branching appends under `Root` or an earlier turn boundary without rewriting history, and model requests fold only the root-to-leaf context path while omitting sibling branches, unanswered tool calls, and UI-only tool `details`.
- **Atomically replaced JSON files:** `providers.json` and `drafts.json` are written to a temporary file in the same directory (accessible only to its owner on Unix), synced, and renamed over the target; each update holds one lock from reading the value to replacing the file and changes memory last, so a failed write leaves memory unchanged. A file that cannot be parsed stops startup with an error naming it and is left untouched.
- **Session deletion:** deleting a session first refuses further input and aborts its run, then removes its draft and its log in that order; when a step fails, the session stays listed and usable, and deleting it again finishes the deletion. The directory the session worked in, bound or generated, is kept.
- **Decoupled provider references:** message entries record only `provider_id`, so deleting a provider preserves historical sessions and messages.
- **Predefined seeding and API keys:** predefined providers and web providers are compiled into `lemma-store` from built-in presets and the missing ones are added during engine startup (`seed_defaults`), keeping existing settings. `providers.json` stores API keys in plaintext, and provider replies return them to clients in plaintext.
