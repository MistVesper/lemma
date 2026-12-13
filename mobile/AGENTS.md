# AGENTS.md — Android client

Supplements [AGENTS.md](../AGENTS.md) (`just source-check` and Detekt enforce lowercase package names, `_prop` private backing properties, `androidMain` source placement, and `ui/<feature>/` import boundaries).

- **KDoc:** write a compact contract on public APIs opening with a summary phrase; omit KDoc on self-explanatory members.
- **Session grouping:** Android sessions have no bound directory, so the session list groups by recency rather than directory.
- **UniFFI boundary:** a public API change in `crates/lemma-uniffi` changes the generated Kotlin API in `:mobile:shared`.
