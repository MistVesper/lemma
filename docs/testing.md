# Testing

English | [中文](testing.zh.md)

How Lemma organizes, runs, and measures tests across the repository.

## Tiers

| Area    | Command                                            | Placement and runtime                                                                                                                                                                                                                                                                                                                                  |
| ------- | -------------------------------------------------- | ------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------ |
| Rust    | `just rust-test` (`cargo nextest run --workspace`) | Unit tests in `#[cfg(test)] mod tests` at the bottom of the source file; public-API integration tests in `<crate>/tests/`. `nextest` runs each test in its own process and skips doctests; `NEXTEST_PROFILE=ci` writes JUnit XML per [.config/nextest.toml](../.config/nextest.toml). Compiling `lemma-daemon` requires `web/dist` (`just web-build`). |
| Web     | `just web-test` (`vitest run`)                     | Sibling `src/**/*.test.{ts,tsx}` files in `happy-dom` with Testing Library and English locales.                                                                                                                                                                                                                                                        |
| Desktop | `just desktop-test` (`vitest run`)                 | Sibling `src/**/*.test.ts` files with `electron` mocked.                                                                                                                                                                                                                                                                                               |
| Android | `just android-test`                                | JVM and Robolectric unit tests of `:android-native` (`src/test`), running without a device.                                                                                                                                                                                                                                                            |
| E2E     | `just e2e-test` (`playwright test`)                | Journeys in `e2e/journeys/*.spec.ts` through the web client of `lemma-daemon` and unpackaged Electron ([End-to-end journeys](#end-to-end-journeys)).                                                                                                                                                                                                   |

For fast Rust debugging loops, target one crate and test filter with `cargo nextest run -p <crate> <filter> --no-capture` (with `RUST_BACKTRACE=1` for panic backtraces) instead of running the full workspace.

### End-to-end journeys

A journey drives one client through its interface over the real engine and a data directory of its own, while a loopback vendor streams the reply scripts in [e2e/replies/](../e2e/replies/). `just e2e-test` runs the web and desktop journeys, and `just android-test` runs the Android ones in `AndroidJourneysTest` with the same scripts. A web or desktop journey fails when its client contacts a host other than loopback and `models.dev`, whose requests a local proxy rejects.

`just e2e-test` uses the builds already present, so rebuild the parts you changed first. A fresh checkout needs all of them:

```sh
npx --no-install playwright install chromium
npx --no-install install-electron
just web-build
cargo build -p lemma-daemon -p lemma-napi
just desktop-build
just e2e-test
```

Arguments go to Playwright, such as `just e2e-test -g turn.stop`. On Linux without a display, run the recipe under `xvfb-run --auto-servernum`. A failed journey leaves its Playwright trace, engine logs, session logs, and captured vendor requests in `e2e/test-results/`. `just e2e-ui` opens the journeys in the Playwright UI, which steps through each one with its DOM snapshots.

#### Journey atlas

A passed journey records a frame and the vendor requests of each step under `tmp/reports/journeys/`. `just journeys-atlas` renders the recordings present to `tmp/reports/journeys-atlas.html`, one self-contained page that places the web, desktop, and Android frames of each feature side by side. `just journeys-verify` runs these commands in order:

```sh
just e2e-test
./gradlew :android-native:testDebugUnitTest --tests "*.AndroidJourneysTest" --rerun
just journeys-atlas
```

A step has the same key in every client, passed to `recorder.step`; the atlas aligns the frames by that key. E2E CI uploads the web and desktop atlas in the `e2e-journeys` artifact of every run.

## Coverage

All four areas separate non-blocking coverage reporting (`just rust-cov`, `just web-cov`, `just desktop-cov`, `just android-cov`) from strict 100% consolidation audits (`just rust-cov-strict`, `just web-cov-strict`, `just desktop-cov-strict`, `just android-cov-strict`):

- **Pull request and `main` CI:** runs the report recipes to collect LCOV or Kover XML and upload to Codecov without failing on uncovered lines.
- **Web and Desktop strict audit:** fails below 100% statement, branch, function, and line coverage via `--coverage.thresholds.100` (exclusions live in [web/vite.config.ts](../web/vite.config.ts) and [desktop/vitest.config.mts](../desktop/vitest.config.mts)).
- **Rust strict audit:** fails on any uncovered line or function across the workspace via `cargo llvm-cov nextest` (exclusions live in [.cargo/config.toml](../.cargo/config.toml)). Use `just rust-cov-pkg <crate>` to inspect one crate's own test coverage (shared crates such as `lemma-core` also receive coverage from downstream crates under `just rust-cov-strict`).
- **Android strict audit:** fails on any uncovered line, uncalled method, or missed branch outside Composable functions via Kover and `verifyCoverage` (exclusions live in [android-native/build.gradle.kts](../android-native/build.gradle.kts)).

[codecov.yml](../codecov.yml) sets `informational: true` on project status and disables patch status so pull requests display coverage deltas without blocking iteration. Each area uploads coverage only when its path-filtered CI workflow runs, so every flag carries forward its last report.

## Static checks and periodic audits

| Command | Scope | Timing | Behavior |
| ------- | ----- | ------ | -------- |
| `just source-check` | Tracked source files and crate/client boundaries | Pull request (`Repo CI`) and pre-push | Warns above 300 production lines; fails above 500 lines and on naming, marker, or boundary violations |
| `just source-check-strict` | Tracked source files and crate/client boundaries | Periodic consolidation | Fails above the 300-line production file target and on naming, marker, or boundary violations |
| `just deadcode-check` | TypeScript (`web/`, `desktop/`, `e2e/`, `scripts/`) via `knip` | Pull request (`Repo CI`) and pre-push | Fails on unused files, exports, or dependencies ([knip.json](../knip.json)) |
| `just rust-lint-check` | Rust workspace, then `lemma-surface` for `wasm32-unknown-unknown` | Pull request (`Rust CI`); `just check-plan` selects it or its per-crate form pre-push | Fails on any Clippy warning; the second run lints `wasm.rs`, which only that target compiles |
| `just dup-check` | Source files via `jscpd` | Periodic consolidation ([lemma-refactor](../.agents/skills/lemma-refactor/SKILL.md)) | Prints clone counts and exits 0 (no failure threshold in [.jscpd.json](../.jscpd.json)) |
| `just rust-cov-strict`, `just web-cov-strict`, `just desktop-cov-strict`, `just android-cov-strict` | Rust, Web, Desktop, Android | Periodic consolidation | Enforces 100% coverage across each area |

## Real implementations over mocks

Prefer shipping implementations and fake only the model network boundary:

- Use temporary directories for Rust storage and tools, create storage faults in the file system (such as a directory in the place of a staged file), and feed scripted vendor SSE or loopback HTTP responses into real adapters, `Engine`, and `ClientConnection`.
- Test the reduction of the session view state in `crates/lemma-surface`, once for all three clients. Its tests are deterministic: they pass the current time into `SessionSurface`, answer every returned effect themselves, and need no I/O, timer, or engine.
- On Android, run `SettingsRepository` over the in-memory `SharedPreferences` of `inMemoryPreferences()` and test `UniffiLemmaApi` against the host build of `lemma-uniffi` in the test process with a loopback mock model server.
- Run web tests against the real `surface.wasm`: `virtualServers` in [web/vite.config.ts](../web/vite.config.ts) lets `happy-dom` fetch it from `web/src/gen/` without a dev server.
- Use vitest fake timers for time-dependent web logic.

## Writing tests

- **Verify outcomes through public APIs:** assert return values or user-visible results at the module's public interface, keeping tests decoupled from private helpers, internal call details, and underlying storage so internal refactors keep tests green.
- **Define expected outputs independently:** write expected values as explicit literals or standalone fixtures, keeping them independent from the code under test rather than recomputing them with the same logic.
- **Advance one behavior at a time:** when writing tests first, add one failing test for a single concrete behavior, write the minimal code to make it pass, and then move to the next behavior.
