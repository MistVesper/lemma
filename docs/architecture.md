# Lemma Architecture

English | [中文](architecture.zh.md)

Read this before changing anything under `crates/`. Terms follow the [glossary](glossary/README.md); single-crate contracts (including the turn step loop, cancellation/resume, tool confinement, web fallback, and provider format stickiness) live in each crate's `//!` and `///` doc comments.

## Crate layers

| Layer | Crates | Responsibility |
| --- | --- | --- |
| Contracts | `lemma-proto`, `lemma-core`, `lemma-model` | Wire bindings and coded error helpers; canonical trace types; vendor-neutral model interface |
| Domains | `lemma-db`, `lemma-session`, `lemma-provider`, `lemma-crypto` | SQLite setup and migrations; session message trees; provider/model catalog; API-key sealing |
| Execution | `lemma-adapter`, `lemma-tool` | Vendor wire formats and web backends; file, shell, and web tool execution |
| Agent | `lemma-agent` | Turn lifecycle (`start`, `resume`, `abort`), multi-step tool loop, session-directory tool wiring |
| RPC | `lemma-rpc` | ConnectRPC handlers assembled into one router |
| Engine | `lemma-engine` | Data-directory engine assembly and in-process transport |
| Hosts | `lemma-daemon`, `lemma-napi`, `lemma-uniffi` | Daemon binary, Electron Node-API addon, and Android UniFFI facade |

[`architecture-rules.ts`](../scripts/repo-check/architecture-rules.ts) enforces downward-only layer dependencies, restricts SQL table access to `lemma-session` and `lemma-provider`, and keeps `crates/shared/` portable across all hosts ([crates/AGENTS.md](../crates/AGENTS.md)).

## Runtimes

| Runtime | Host | Storage | Tools |
| --- | --- | --- | --- |
| Daemon | `lemma-daemon` (`127.0.0.1:1025` by default; serves embedded `web/dist`) | SQLite at `<LEMMA_DATA_DIR>/lemma.db` | bound directory or per-session workspace |
| Desktop | `lemma-napi` in Electron's utility process ([desktop/AGENTS.md](../desktop/AGENTS.md)) | SQLite at `<userData>/lemma.db` | bound directory or per-session workspace |
| Android | `lemma-uniffi` in-process via OkHttp ([mobile/AGENTS.md](../mobile/AGENTS.md)) | SQLite at `<filesDir>/lemma.db` | per-session workspace |

All three hosts share one data-directory layout: `lemma.db` (SQLite in WAL mode with foreign keys), `secrets.json` (generated on first run with `secret_key` for AES-256-GCM sealing), and `workspaces/` (keep `lemma.db` and `secrets.json` together in backups).

## Contracts across the wire

- **Wire schema and error classification:** `proto/lemma/v1` ([proto/AGENTS.md](../proto/AGENTS.md)) attaches a closed `ErrorReason` (`errors.proto`) via `ErrorInfo` on localizable business errors; infrastructure failures return internal Connect errors with raw English messages and no reason.
- **Pre-stream vs. mid-stream turn errors:** `AgentService.SendMessage` returns validation and setup failures as RPC errors before opening the stream without writing messages; mid-turn failures arrive as a terminal `error` stream event and settle the step's assistant placeholder with status `error`.
- **Transport:** ConnectRPC handlers currently serve unauthenticated requests over local loopback HTTP in `lemma-daemon` and over `InProcessTransport` in `lemma-napi` and `lemma-uniffi`.

## Persistence

- **Append-only message trees:** `lemma_db::open` runs SQLite migrations; branching appends under `Root` or an earlier turn boundary without rewriting history, and model requests fold only the root-to-leaf context path (omitting sibling branches and unanswered tool calls from interrupted turns).
- **Decoupled provider references:** `messages.provider_id` carries no foreign key so deleting a provider preserves historical sessions and messages.
- **Predefined seeding and key sealing:** listing providers or web providers seeds missing predefined rows automatically, and `ProviderService` seals every nonempty API key with AES-256-GCM under a key derived from `secret_key` in `secrets.json`.
