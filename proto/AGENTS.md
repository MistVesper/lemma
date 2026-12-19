# AGENTS.md — Protobuf contracts

Supplements [AGENTS.md](../AGENTS.md) (`Repo CI` lints/builds `proto/lemma/v1/`, and `just source-check` verifies `crates/lemma-proto/build.rs` lists every `.proto` file).

- **Atomicity across consumers:** update `crates/lemma-engine`, `web/`, and `mobile/` together whenever a `.proto` contract changes; never edit or commit generated bindings.
- **Error taxonomy:** attach one `Failure` (`errors.proto`) detail to every error, including internal ones; its kind equals the Connect code, its reason selects the localized text, and its `detail` carries the raw English diagnostic.
