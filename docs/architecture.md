# Lemma Architecture

English | [中文](architecture.zh.md)

Read this before changing anything under `crates/`. Terms follow the [glossary](glossary/README.md); single-crate contracts (including the turn step loop, session event watching, steer/follow-up queueing, tool confinement, web fallback, and provider preset seeding and reset) live in each crate's `//!` and `///` doc comments.

## Crate layers

| Layer | Crates | Responsibility |
| --- | --- | --- |
| Contracts | `lemma-proto`, `lemma-core`, `lemma-model` | Wire bindings and coded error helpers; canonical trace types; vendor-neutral model interface |
| Domains | `lemma-db`, `lemma-session`, `lemma-provider`, `lemma-crypto` | SQLite setup and migrations; JSONL session logs, blob store, and session index; provider/model catalog; API-key sealing |
| Execution | `lemma-adapter`, `lemma-tool` | Vendor wire formats and web backends; dual-channel file, shell, and web tool execution |
| Agent | `lemma-agent` | Session runs (`send_input`, `watch_session`, `abort_session`), steer/follow-up queues, multi-step tool loop, session-directory tool wiring |
| RPC | `lemma-rpc` | ConnectRPC handlers assembled into one router |
| Engine | `lemma-engine` | Data-directory engine assembly and in-process transport |
| Hosts | `lemma-daemon`, `lemma-napi`, `lemma-uniffi` | Daemon binary, Electron Node-API addon, and Android UniFFI facade |

[`architecture-rules.ts`](../scripts/repo-check/architecture-rules.ts) enforces downward-only layer dependencies, restricts SQL table access to `lemma-session` and `lemma-provider`, and keeps `crates/shared/` portable across all hosts ([crates/AGENTS.md](../crates/AGENTS.md)).

Keep presentation state, UI orchestration, and single-client behavior in the clients (`web/`, `desktop/`, `mobile/`); place only domain state, persistence, wire contracts, and model or tool execution shared across all three clients in `crates/shared/`.

## Runtimes

| Runtime | Host | Storage | Tools |
| --- | --- | --- | --- |
| Daemon | `lemma-daemon` (`127.0.0.1:1025` by default; serves embedded `web/dist`) | `<LEMMA_DATA_DIR>/` (`sessions/`, `blobs/`, `lemma.db`) | bound directory or per-session workspace |
| Desktop | `lemma-napi` in Electron's utility process ([desktop/AGENTS.md](../desktop/AGENTS.md)) | `<userData>/` (`sessions/`, `blobs/`, `lemma.db`) | bound directory or per-session workspace |
| Android | `lemma-uniffi` in-process via OkHttp ([mobile/AGENTS.md](../mobile/AGENTS.md)) | `<filesDir>/` (`sessions/`, `blobs/`, `lemma.db`) | per-session workspace |

All three hosts share one data-directory layout: `sessions/` (append-only `.jsonl` session logs), `blobs/` (SHA-256 content-addressed binaries), `lemma.db` (SQLite in WAL mode with foreign keys holding providers and the rebuildable `session_index`), `secrets.json` (generated on first run with `secret_key` for AES-256-GCM sealing), and `workspaces/` (keep `sessions/`, `blobs/`, `lemma.db`, and `secrets.json` together in backups).

## Contracts across the wire

- **Wire schema and error classification:** `proto/lemma/v1` ([proto/AGENTS.md](../proto/AGENTS.md)) attaches a closed `ErrorReason` (`errors.proto`) via `ErrorInfo` on localizable business errors; infrastructure failures return internal Connect errors with raw English messages and no reason.
- **Session input and event streams:** `AgentService.SendInput` validates requests synchronously and either starts a session run or enqueues `steer` / `follow-up` input; `AgentService.WatchSession` replays and streams sequenced `SessionEvent`s (including block-indexed deltas and live tool updates) until the session drains to idle, delivering mid-turn failures as terminal `turn_error` events.
- **Transport:** ConnectRPC handlers currently serve unauthenticated requests over local loopback HTTP in `lemma-daemon` and over `InProcessTransport` in `lemma-napi` and `lemma-uniffi`; `lemma-daemon` answers only requests whose host is `localhost`, a `.localhost` subdomain, or a loopback IP address, so DNS names rebound to the loopback address cannot reach it.

## Persistence

- **Append-only JSONL session trees and rebuildable index:** `lemma-session` persists each session as an append-only `sessions/<session id>.jsonl` log of settled messages and metadata (writing no streaming placeholders) and rebuilds `session_index` in `lemma.db` on startup; branching appends under `Root` or an earlier turn boundary without rewriting history, and model requests fold only the root-to-leaf context path while omitting sibling branches, unanswered tool calls, and UI-only tool `details`.
- **Decoupled provider references:** message entries record `provider_id` without a foreign key so deleting a provider preserves historical sessions and messages.
- **Predefined seeding and key sealing:** listing providers or web providers seeds missing predefined rows automatically, and `ProviderService` seals every nonempty API key with AES-256-GCM under a key derived from `secret_key` in `secrets.json`.
