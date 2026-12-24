# AGENTS.md — Rust workspace

Supplements [AGENTS.md](../AGENTS.md) (`Cargo.toml` workspace lints, enforced with `-D warnings` by `just rust-lint-check`, and `just source-check` enforce doc sections, `SAFETY` comments, `unwrap`/`dbg!`/`println!` bans, `mod.rs` bans, and crate layer boundaries).

## Code

- **Control flow:** keep iterator chains short and pure; use a `for` loop when branching or mutating outer state, `let-else` for guards, and exhaustive `match` for multi-way branching.
- **Imports:** group `std`, external crates, then workspace crates, one module per `use`. Import types/traits unqualified; call free functions via their module (`persist::settle()`); import single-use traits inside the function; allow `use super::*` only in `#[cfg(test)] mod tests`.
- **Module layout:** parent modules (crate roots included) hold only `mod` declarations, re-exports, and `fn main`; leaf files match their primary item (`ClientConnection` in `client_connection.rs`), or split methods one file per resource (`session_service/messages.rs`).
- **Ownership and polymorphism:** borrow inputs (`&str`, `&[T]`, `Option<&T>`), reserve `Arc` for values shared across tasks or handlers, and prefer generics and concrete parameters over `dyn Trait` and `impl Into<T>` (`dyn` stays only for heterogeneous registries and UniFFI).
- **Wire and surface contracts:** update `crates/lemma-engine`, `crates/lemma-surface`, `web/`, and `mobile/` in the same change whenever `lemma_core::wire` changes, and `crates/lemma-uniffi`, `web/`, and `mobile/` whenever the public API of `lemma_surface` changes; never hand-edit or commit the generated TypeScript types, Kotlin bindings, or `surface.wasm`.
- **Iteration and checks:** iterate with `cargo check -p <crate>` and single-crate `cargo nextest run -p <crate>` while exploring (workspace lints warn in `Cargo.toml` so temporary `dbg!`, `.clone()`, and incomplete docs do not block local builds); before finishing, clear warnings and run `cargo clippy -p <crate> --all-targets -- -D warnings` (single-crate Clippy must pass `-D warnings`), `cargo nextest run -p <crate>`, and `just source-check`. Inspect a crate's own coverage with `just rust-cov-pkg <crate>` and enforce workspace-wide 100% coverage with `just rust-cov-strict` during periodic consolidation ([docs/testing.md](../docs/testing.md#coverage)).

## Doc comments

- `//!` appears only at crate roots or top-level public modules to state role and invariants.
- Narrow crate-internal items to `pub(crate)` instead of writing filler `///` docs; functions that merely propagate a callee's error name that source in one `# Errors` line.
