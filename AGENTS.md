# AGENTS.md

Lemma runs LLM agents for web, desktop, and Android clients from one Rust core. Read [docs/architecture.md](docs/architecture.md) before changing `crates/`; follow [docs/AGENTS.md](docs/AGENTS.md) for documentation. [justfile](justfile) (`just --list`, `just check-plan`) owns workspace commands; never commit `.env` or local data directories ([docs/development.md](docs/development.md#environment-variables)).

## Conventions

- **Scaffold with generators** (`cargo new`, `npm create`).
- **Names, modules, and types explain themselves.** Use plain terms, one term per concept ([glossary](docs/glossary/README.md)), singular for one item or modifier (`lemma-provider`, `features/provider/`, `ProviderPanel`), and plural for collections (`crates/`, `messages: Vec<Message>`, `list_messages`). Keep one primary item per file with public entry points above private helpers in order of first use.
- **Keep control flow linear and internal parameters explicit.** Use guard clauses and early returns to avoid deep nesting; require explicit arguments on internal functions, constructors, and types, reserving defaults for user-facing or external configuration entry points.
- **Model mutually exclusive states and transitions explicitly.** Represent lifecycle stages and concurrent flows as one algebraic sum type whose variants carry only the fields valid in that stage; identify each dialog or async attempt so that a stale completion leaves newer state untouched; return typed rejections from invalid transitions; and keep transitions pure, executing I/O effects at the owning boundary. Clippy `struct_excessive_bools` (`Cargo.toml`) flags structs built from flags, and `typescript/switch-exhaustiveness-check` (`.oxlintrc.json`) and Detekt `ElseCaseInsteadOfExhaustiveWhen` (`android-native/detekt.yml`) enforce exhaustive matching.
- **No inline comments by default, and enforce rules via lints.** Design rationale belongs in docs or commit bodies; doc comments use the compact subtree `AGENTS.md` forms; deferred work goes to GitHub issues. Encode repeatable conventions in Clippy, oxlint, Detekt, or `just source-check` (`just source-check`, Clippy, and oxlint enforce file size, naming, marker, and debug-output bans).
- **Write logic for a defined scenario.** Explain the concrete scenario before adding defensive limits, fallbacks, validation, or degraded paths, and let the user decide.
- **Phrase specs and docs positively by default;** boundaries and exclusions may use negative phrasing.

## Engineering principles

- **Code is truth.** Treat executable source, schemas, generated outputs, and check results as authoritative; verify every claim, diagnosis, and document against live code, and generate or mechanically verify derived files instead of maintaining hand-synced copies.
- **Shift left.** Enforce invariants at the earliest mechanical stage (types, constructors, schemas, generators, lints, `just source-check`, and automated tests) so defects fail before manual review.
- **First principles.** Reason from concrete runtime, platform, and user-task constraints down to root causes at the owning layer; fix owning contracts directly without symptom patches.
- **Keep no backward compatibility.** Delete obsolete code, APIs, fields, and settings outright. Discuss migrations of persisted data (such as `sessions/*.jsonl` and `providers.json`) with the user in detail before writing them.
- **Build the simplest long-term design for the current requirement.** Add no speculative abstraction or option; grow end-to-end in layers; keep modules focused on one concern ([lemma-improve-architecture](.agents/skills/lemma-improve-architecture/SKILL.md)).
- **Reuse before writing, and follow proven designs.** Prefer mature third-party libraries unless a stated requirement rules them out; study how mature products solve the problem before designing.

## Answering and acting on requests

- **Communicate with the user in Chinese in an objective technical register.** Use established academic and industry terms ([glossary](docs/glossary/README.md)), avoiding coined labels, colloquialisms, personification, metaphor, hyperbole, and "X, not Y" ("是 X，不是 Y") phrasing; name every referent explicitly and use neutral nouns for table headers and categories (repository code, comments, commit messages, `AGENTS.md`, and skills remain English per [docs/pairing/README.md](docs/pairing/README.md#scope-and-exclusions)).
- **State boundaries once without defensive disclaimers.** Answer directly without hedging, preemptive refutation of claims the user never made, or reflexive negative qualifiers ("不能证明", "不代表", "不等于", "不足以判断", "不能保证"); state material unknowns, preconditions, and risks plainly once.
- **Verify hypotheses before agreeing.** Treat confirmation-seeking questions ("right?", "对吧？", "是不是？") and prescribed fixes as open hypotheses; check code and contracts first and open with the finding, omitting filler agreement.
- **Lead with the correction and stop before editing.** When a premise, diagnosis, or requested mechanism is wrong or inferior, state the concrete codebase evidence in the first sentence, propose the root-cause fix, and wait for alignment before changing files.

## Verification

- **Run the narrowest owning check once** (`cargo nextest run -p <crate>` or the test file; `just check-plan` selects pre-push checks; see [docs/testing.md](docs/testing.md)).
- **Ask before compiling the whole Rust workspace or the Android app** (any Cargo command without `-p`/`--package`, `just rust-build`, `just rust-lint`, `just rust-lint-check`, `just rust-test`, `just rust-cov`, `just rust-cov-strict`, and every `android-*` recipe except `just android-fmt` and `just android-fmt-check`). Report skipped checks as not run, never passing.
- **Scope subagents** to explicit files and checks; stop and report if wider access is needed.

## Git and documentation

- **Never edit or commit on `main` directly** unless asked; use a `<type>/<topic>` branch (or a separate worktree for broad or parallel work per [docs/development.md](docs/development.md#worktrees)).
- **Commit, push, and merge only on explicit request** ([lemma-commit](.agents/skills/lemma-commit/SKILL.md)). Split independent concerns into atomic commits, stage explicitly with `git add <file>`, and preserve concurrent user edits.
- **Sync GitHub Project status when work is confirmed:** follow [docs/development.md#github-project](docs/development.md#github-project); once the user selects a batch of issues or confirms starting work on an issue without a pull request, update the active board (`Todo` for queued items, `In Progress` for active work, and back to `Todo` or `Backlog` if deferred) via `gh project` without a separate prompt, and use `Closes #<n>` or `Refs: #<n>` when landing commits. When moving an issue to `In Progress`, record today's `Start date` if helpful, write `Target date` (`YYYY-MM-DD`) only from a user-confirmed date or an existing milestone `dueOn` (never from timestamps or guesses), and leave `Target date` blank while briefly asking the user whether to set one if no date was given.
- **Update docs with code:** keep affected READMEs, doc comments, and [bilingual pairs](docs/pairing/README.md) in sync, and update [feature statuses](docs/features/README.md) (`docs/features/features.yaml`) when user-visible capabilities, wire or surface inputs, or tools change.
