# Development

English | [中文](development.zh.md)

How to set up a machine for Lemma and run each client. [justfile](../justfile) (`just --list`) owns the full command list.

## Setup

### Prerequisites

- [mise](https://mise.jdx.dev/) installs the tools pinned in [mise.toml](../mise.toml), verifies them against [mise.lock](../mise.lock), and wraps `cargo` through [mbx](https://mr-boxington.jdx.dev/).
- [rustup](https://rustup.rs/) installs the toolchain, components, and `wasm32-unknown-unknown` target pinned in [rust-toolchain.toml](../rust-toolchain.toml); the Android Gradle build installs the Android Rust targets required for the selected ABIs automatically.
- For Android only: an Android SDK (`ANDROID_HOME` or `sdk.dir` in `local.properties`) with the NDK version pinned as `android-ndk` in [gradle/libs.versions.toml](../gradle/libs.versions.toml) under `<sdk>/ndk/`.

Gradle aligns the CLI, Android Studio, and CI onto the `mise`-managed Adoptium JDK via [gradle/gradle-daemon-jvm.properties](../gradle/gradle-daemon-jvm.properties), and [gradle.properties](../gradle.properties) disables automatic JDK downloads in Gradle. Because GUI processes such as Android Studio start without running shell hooks, expose the `mise`-installed JDK to them so they share the same Gradle Daemon with the CLI: on Windows, point the user `JAVA_HOME` environment variable to the `%LOCALAPPDATA%\mise\installs\java\temurin-25` junction directory; on macOS and Linux, set a global `JAVA_HOME` or configure `org.gradle.java.installations.paths` in `~/.gradle/gradle.properties`.

### Windows

Native Windows is the primary environment. `just` runs recipes with `sh`, so a POSIX `sh` (such as Git for Windows' `bin`) must be on `PATH`.

`mbx` links `target/` into `%LOCALAPPDATA%\mbx`, which requires Windows Developer Mode (otherwise Cargo falls back to a plain `target/` directory; see [mbx on Windows](https://mr-boxington.jdx.dev/installation#windows)). Editors, Android Studio, and coding agents pick up the mise `cargo` wrapper only when `%LOCALAPPDATA%\mise\command-wrappers\bin` precedes `%USERPROFILE%\.cargo\bin` on the user `Path`; restart them after changing `Path`.

To speed up Rust compilation, linking, and `nextest` process startup on Windows, exclude the repository checkout (or at least `target/`), `%LOCALAPPDATA%\mbx`, `%USERPROFILE%\.cargo`, and `%USERPROFILE%\.rustup` from Windows Defender real-time scanning, or host the checkout and `mbx` cache on a Windows 11 Dev Drive (ReFS).

### First-time setup

From the repository root:

```sh
mise install
rustup toolchain install
npm ci
```

### Run the clients

- **Daemon and web:** `just web-build` then `just rust-dev` (`lemma-daemon` embeds `web/dist` at compile time and serves `http://127.0.0.1:1025`). For hot reload against a running daemon, run `just web-dev`. The web build, dev, lint, and test scripts first run `npm run gen:wire`, which uses Cargo to generate the TypeScript types in `web/src/gen/wire/` and `web/src/gen/surface/` and to compile `web/src/gen/surface.wasm` ([architecture.md](architecture.md#crate-layers)), so web-only work also needs the Rust toolchain with the `wasm32-unknown-unknown` target.
- **Desktop:** `just desktop-dev` builds `lemma-napi`, builds the web renderer, and launches Electron ([desktop/AGENTS.md](../desktop/AGENTS.md)). `just desktop-package` packages a release build of the app, and `just desktop-make` also makes its installers for the host platform.
- **Android:** `just android-build` assembles the debug APK for `arm64-v8a` (or the connected device's primary ABI in Android Studio; pass `-Plemma.android.abis=all` or a comma-separated subset such as `-Plemma.android.abis=x86_64` to override, and `-Plemma.rust.profile=release` for release JNI libs across all four ABIs; [android-native/AGENTS.md](../android-native/AGENTS.md)).

## Reference

### Environment variables

| Variable | Reader | Meaning |
| --- | --- | --- |
| `LEMMA_DATA_DIR` | `lemma-daemon` | Data directory for `lemma.lock`, `sessions/`, `providers.json`, `auth.db`, `environment.json`, `drafts.json`, `cache/`, `workspaces/`, `scratch/`, and `logs/` (default `./data`) |
| `LEMMA_PORT` | `lemma-daemon` | TCP port `lemma-daemon` binds on `127.0.0.1` (default `1025`) |
| `RUST_LOG` | `lemma-daemon`, `lemma-napi`, `lemma-uniffi` | `tracing` filter directives for the console and `logs/` output (default `info`) |
| `LEMMA_ENGINE_PROFILE` | `desktop/` | Cargo profile of `lemma-napi` for unpackaged runs (default `debug`) |
| `ANDROID_HOME` | `android-native` Gradle build | Android SDK location (`local.properties` is the alternative) |

`lemma-daemon` loads `.env` from its working directory or nearest parent; process environment variables take precedence.

### Worktrees

Create a separate worktree beside the main checkout for large tasks or parallel work ([AGENTS.md](../AGENTS.md#git-and-documentation)):

```sh
git worktree add ../lemma-<topic> -b <type>/<topic>
cd ../lemma-<topic>
npm ci --prefer-offline
```

- Run `npm ci` in each worktree: `node_modules/@lemma/*` links use absolute junctions on Windows, so copying `node_modules/` from the main worktree resolves to the wrong sources.
- Copy gitignored `.env` or `local.properties` from the main worktree if needed, and run `just web-build` before compiling `lemma-daemon`.
- After removing a worktree (`git worktree remove ../lemma-<topic>`), Windows leaves behind `node_modules/@lemma` junctions and the outer folder; delete the leftover directory manually.

### Build cache

Cargo runs through `mbx` (via `[wrappers.cargo]` in `mise.toml`), reusing compiler outputs across worktrees and CI (`cargo check` and `cargo clippy` build in `target/check/`). Use `mbx doctor` to check setup, `mbx explain --last` to inspect cache hits, and `MBX_DISABLE=1` to bypass it for one command.

Default Cargo invocations omit the `cdylib` hosts (`lemma-napi`, `lemma-uniffi`) and `lemma-uniffi-bindgen` via `default-members` in [Cargo.toml](../Cargo.toml); pass `-p <crate>` or `--workspace` when targeting them. To diagnose slow builds or unexpected rebuilds, run `cargo test -p <crate> --no-run --timings` (inspecting `target/cargo-timings/cargo-timing.html`) or `CARGO_LOG=cargo::core::compiler::fingerprint=info cargo check -p <crate>`.

### CI workflows

Check and coverage workflows under [.github/workflows/](../.github/workflows/) call the same `just` recipes as local runs. Inspect each workflow file for its triggers, path filters, OS matrix, and caching setup.

Pull request and `main` push runs use one Ubuntu runner per job; the `ubuntu-latest` test leg of each area also collects coverage and uploads to Codecov ([testing.md](testing.md#coverage)). The [Nightly workflow](../.github/workflows/nightly.yml) calls the same workflows with `full: true`, which adds the Windows, macOS, and Linux arm64 legs, every Android ABI, and desktop packaging, and runs CodeQL analysis of every language; CodeQL runs only in Nightly or by manual dispatch. To validate platform-specific code before merging, dispatch the affected workflow on the branch with `full` checked.

Each job installs only the mise tools its `install_args` names: every workflow sets `MISE_AUTO_INSTALL: false`, so no command installs the rest of `mise.toml` on demand, and a job that needs another tool adds it to `install_args`.

The [Models snapshot workflow](../.github/workflows/models-snapshot.yml) runs `just models-snapshot` every week and, when the snapshot changed, creates or updates one pull request from `chore/models-snapshot` and dispatches Repo CI and Rust CI on that branch.

[Repo CI](../.github/workflows/repo-ci.yml) enforces `just actions-lint-check` before merge, running `arbitre --strict-exit` configured by [.github/arbitre.yaml](../.github/arbitre.yaml) (with `shellcheck` for `run:` scripts) across `.github/`; `just check-plan` selects this recipe when `.github/` or `mise.toml` changes.

### GitHub Project

Work items are tracked on the active non-template `Lemma Product <YYYY>` board under the `MistVesper` organization. Scripts and CLI commands resolve the active board, `Status` field, and option identifiers dynamically through `gh project list`, `gh project field-list`, and `gh project item-list` so annual board rollovers keep working without edits.

- **`Backlog`:** newly opened issues (added automatically by board rules), unscheduled items, and long-lived roadmap tracking (`#142`).
- **`Todo`:** issues queued into the active batch to pick up next, plus open pull requests without a linked issue.
- **`In Progress`:** issues under active implementation. Opening a pull request whose body contains `Closes #<n>` moves the issue automatically; when developing on a local branch or worktree that lands directly on `main` without a pull request, move the issue to `In Progress` when work starts (in the board UI or with `gh project item-edit`), and move it back to `Todo` or `Backlog` if work is paused or dropped.
- **`Done`:** closed issues and merged pull requests, moved automatically when a pull request body or commit trailer landing on `main` includes `Closes #<n>` or `Fixes #<n>` (archived automatically after two weeks). Partial work uses `Refs: #<n>` and either remains open in the column matching its next step or closes alongside a dedicated follow-up issue.

Schedule dates use the active board's `Target date` field (`YYYY-MM-DD`) as the primary due date, with `Start date` (`YYYY-MM-DD`) optional for span tracking in the board's Roadmap view. When an open issue or pull request has no `Target date` and belongs to a repository milestone with `dueOn`, external calendars and scripts fall back to the first ten characters (`YYYY-MM-DD`, UTC) of its milestone's `dueOn`; `createdAt`, `updatedAt`, and `closedAt` are operational timestamps and never serve as due dates. Items in `Backlog` and `Todo` leave `Target date` unset by default (a `Todo` item with a fixed deadline may set it early), and active items receive a `Target date` (and optional `Start date`) when moving to `In Progress` with a concrete target; closed items, `Done` items, standing tracking issues (`#142`, `#260`), externally blocked items, and unscheduled items omit due dates. `DraftIssue` cards are for temporary scratch ideas; convert a draft to a repository issue before moving it to `Todo` or `In Progress` so it carries a stable global node ID across annual boards.

During annual board rollover from `Lemma Product <YYYY>` to `Lemma Product <YYYY+1>`, create the new board from `[TEMPLATE] Lemma Product` (which already defines `Target date` and `Start date`), link it to [MistVesper/lemma](https://github.com/MistVesper/lemma), enable `Sync with issue status` and `Auto-add to project`, and copy every remaining open item's `Status`, `Target date`, and `Start date` values alongside `gh project item-add`. Verify that the open-item count and every copied date match the previous board before disabling `Auto-add to project` on or closing the old board.

### Data file formats

Repository-owned data that a generator or build reads uses YAML or JSON by content; third-party tool configuration uses the format its tool reads.

- **YAML:** hand-written text that needs comments or bilingual prose, such as UI strings in [i18n/](../i18n/README.md), [glossary.yaml](glossary/glossary.yaml), and [translation-pairing records](pairing/README.md) (`foo.pairing.yaml`).
- **JSON:** structured data bound to a JSON-based standard or parsed by a Rust build, such as [design/tokens.json](../design/tokens.json) (W3C Design Tokens format) and predefined provider presets in [crates/lemma-provider/presets/](../crates/lemma-provider/presets/) (baked by `crates/lemma-provider/build.rs` with `serde_json`). `just models-snapshot` downloads the models.dev registry into `crates/lemma-provider/models-dev/snapshot.json`, which the same build script compresses into the binary; run it after raising the schema version of `CatalogFile`. The build script reads the file while `just models-snapshot` compiles, so when it is missing or contains merge conflict markers, restore it first with `git checkout origin/main -- crates/lemma-provider/models-dev/snapshot.json`.
