---
name: lemma-pre-push-checks
description: Use before pushing Lemma commits or claiming checks pass, to select the local checks that cover the outgoing diff by the directories it touches, instead of reflexively running the whole repository suite.
---

# Lemma pre-push checks

Run the relevant local checks once before pushing:

```sh
git status --short --branch
just check-plan origin/main...HEAD
```

`just check-plan` (`scripts/repo-check/gen-check-plan.ts`) computes the ordered checks (`just` recipes and single-crate Cargo commands) covering the outgoing diff and marks commands that fall under the workspace Rust or Android compile-consent rule in [AGENTS.md](../../../AGENTS.md#verification).

## Non-mechanical obligations

- **`lemma-daemon` embedded assets:** compiling the Rust workspace compiles `lemma-daemon` (`rust-embed` over `web/dist`); run `just web-build` first if `web/dist` is missing or stale.
- **Model-visible changes:** when a change alters prompts, `ToolSpec` descriptions, or provider requests, exercise it in a live session without printing keys.
- **Failures:** stop and fix failing checks before pushing; if an environment mismatch blocks a check, report the exact command and output to the user.

## Push

Push only on explicit user request:

1. Run the planned checks once.
2. Push the branch (never force-push `main`; for a rebased feature branch, use `git push --force-with-lease=<branch>:<observed-oid>`).
3. Verify `git rev-parse HEAD origin/<branch>` and confirm remote CI started with `gh pr checks` (or `gh run list --branch main --limit 5` after landing on `main`).

## Remote CI

Continue local work immediately after confirming remote CI started; omit polling or waiting for workflow completion. Check the previous run asynchronously with `gh run list --branch main --limit 5` before the next merge to `main` or before broad edits on affected platforms. Fix failures in the baseline of the area about to be edited first; batch unrelated or deferred CI failures for consolidated cleanup.
