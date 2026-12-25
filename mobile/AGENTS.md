# AGENTS.md — Android client

Supplements [AGENTS.md](../AGENTS.md) (`just source-check` and Detekt enforce lowercase package names, `_prop` private backing properties, `androidMain` source placement, and `ui/<feature>/` import boundaries).

- **KDoc:** write a compact contract on public APIs opening with a summary phrase; omit KDoc on self-explanatory members.
- **Session grouping:** The Android session list groups by recency; the directory sheet opened from the composer shows and changes the directories a session is bound to, and creates and deletes workspaces.
- **UniFFI boundary:** UniFFI generates the Kotlin API of `:mobile:shared` from the exported types of `crates/lemma-core` and `crates/lemma-surface` and the facade in `crates/lemma-uniffi`; a public API change in any of the three changes it.
