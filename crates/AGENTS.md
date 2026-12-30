# AGENTS.md — Rust workspace

Supplements [AGENTS.md](../AGENTS.md) (`Cargo.toml` workspace lints, enforced with `-D warnings` by `just rust-lint-check`, and `just source-check` enforce doc sections, `struct_excessive_bools`, `SAFETY` comments, `unwrap`/`dbg!`/`println!` bans, `mod.rs` bans, and crate dependency boundaries).

## Code

- **Control flow:** keep iterator chains short and pure; use a `for` loop when branching or mutating outer state, `let-else` for guards, and exhaustive `match` for multi-way branching, naming every variant of internal domain enums without a catch-all `_` arm. Write state machines as transition functions free of I/O that apply an input to the state and return the effects for the caller to run (`crates/lemma-engine/src/agent/transition.rs`, `SurfaceEffect` in `lemma-surface`).
- **Imports:** group `std`, external crates, then workspace crates, one module per `use`. Import types/traits unqualified; call free functions via their module (`persist::settle()`); import single-use traits inside the function; allow `use super::*` only in `#[cfg(test)] mod tests`.
- **Module layout:** parent modules (crate roots included) hold only `mod` declarations, re-exports, and `fn main`; leaf files match their primary item (`ClientConnection` in `client_connection.rs`), or split methods one file per resource (`session_service/messages.rs`).
- **Ownership and polymorphism:** borrow inputs (`&str`, `&[T]`, `Option<&T>`), reserve `Arc` for values shared across tasks or handlers, and prefer generics and concrete parameters over `dyn Trait` and `impl Into<T>` (`dyn` stays only for heterogeneous registries and UniFFI).
- **Wire and surface contracts:** update `crates/lemma-engine`, `crates/lemma-surface`, `web/`, and `android-native/` in the same change whenever `lemma_core::wire` changes, and `crates/lemma-uniffi`, `web/`, and `android-native/` whenever the public API of `lemma_surface` changes; never hand-edit or commit the generated TypeScript types, Kotlin bindings, or `surface.wasm`.
- **Iteration and checks:** iterate with `cargo check -p <crate>` and single-crate `cargo nextest run -p <crate>` while exploring (workspace lints warn in `Cargo.toml` so temporary `dbg!`, `.clone()`, and incomplete docs do not block local builds); before finishing, clear warnings and run `cargo clippy -p <crate> --all-targets -- -D warnings` (single-crate Clippy must pass `-D warnings`), `cargo nextest run -p <crate>`, and `just source-check`. Inspect a crate's own coverage with `just rust-cov-pkg <crate>` and enforce workspace-wide 100% coverage with `just rust-cov-strict` during periodic consolidation ([docs/testing.md](../docs/testing.md#coverage)).

## Cross-crate contracts

[docs/architecture.md](../docs/architecture.md) describes these designs; keep these invariants when changing them:

- **Crate dependencies:** change a dependency between workspace crates together with its `CRATE_DAG` entry in [architecture-rules.ts](../scripts/repo-check/architecture-rules.ts), and reach network, HTML parsing, and host process APIs only through the crates `EXTERNAL_OWNERS` names there.
- **Session list and control:** publish every change of a listed session through `SessionTable` (`lemma-engine`), take no other lock while it is locked, and reduce its `WatchSessions` frames only in `SessionList` (`lemma-surface`). Classify each new `Request` in `RequestHandler::admit`, so that a request changing a session is refused while another connection controls it.
- **Session directories:** treat `directories` as a flat list of equal peers without a primary one, and normalize every list to bind with `WorkspaceService::normalize_directories`, which refuses the data directory except directories inside `workspaces/`. Only a session with an empty `directories` list uses `scratch/<session id>`.
- **Execution environment:** apply `environment.json` (`shell`, `extra_path`, and `variables`) only to `shell` child processes in `LocalExecEnv`; name only the resolved shell id in `<environment_context>`, and keep `extra_path` and `variables` out of it and of `wire` messages; clients read and change it only through `GetEnvironment` and `UpdateEnvironment`.
- **Context updates:** keep the system prompt static, record values that can change during a session in the `ContextUpdate` of a user message, and leave it out of `wire` messages.
- **Provider presets:** keep one file per vendor in `crates/lemma-provider/presets/`, listing its API formats in the canonical order of `ApiFormat`, which `build.rs` enforces. `NewModels` prefers an exact preset match, then `ModelRegistry` metadata, then the defaults of the API format.

## Doc comments

- `//!` appears only at crate roots or top-level public modules to state role and invariants.
- Narrow crate-internal items to `pub(crate)` instead of writing filler `///` docs; functions that merely propagate a callee's error name that source in one `# Errors` line.
