# AGENTS.md — Android client

Supplements [AGENTS.md](../AGENTS.md) (`just source-check` and Detekt enforce lowercase package names, `_prop` private backing properties, `ui/<feature>/` import boundaries, and exhaustive `when` branches through `ElseCaseInsteadOfExhaustiveWhen`). Sibling `ui/<feature>/` packages never import each other; share reusable controls through `ui/components/` and compose cross-feature collaborators in `App.kt`.

- **Layout:** `:android-native` is one Jetpack Compose application module with production sources in `src/main` and JVM and Robolectric tests in `src/test`.
- **KDoc:** write a compact contract on public APIs opening with a summary phrase; omit KDoc on self-explanatory members.
- **Session grouping:** The Android session list groups by recency; the directory sheet opened from the composer shows and changes the directories a session is bound to, and creates and deletes workspaces.
- **State and navigation:** model screen, sheet, and dialog lifecycles as `sealed interface` types matched by exhaustive `when` branches, and mount `NavHost` inside `AppState.Ready` in `App.kt` so that Activity recreation preserves the back stack. Express one-shot navigation and scroll intents that outlive an Activity as sealed state variants in the ViewModel (a terminal state, or a refusal with an `attemptId`), consumed by the active composable.
- **UniFFI boundary:** UniFFI generates the Kotlin API of `:android-native` from the exported types of `crates/lemma-core` and `crates/lemma-surface` and the facade in `crates/lemma-uniffi`; a public API change in any of the three changes it.
