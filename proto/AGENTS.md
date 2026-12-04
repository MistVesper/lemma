# AGENTS.md — Protobuf contracts

Supplements [AGENTS.md](../AGENTS.md) (`Spec CI` lints/builds `proto/lemma/v1/`, and `just source-check` verifies `crates/shared/lemma-proto/build.rs` lists every `.proto` file).

- **Atomicity across consumers:** update `crates/shared/lemma-rpc`, `web/`, and `mobile/` together whenever a `.proto` contract changes; never edit or commit generated bindings.
- **Error taxonomy:** attach `ErrorReason` (`errors.proto`) via `ErrorInfo` for localized user-facing business errors; return `internal` with no reason for infrastructure failures.
