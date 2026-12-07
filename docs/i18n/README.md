# Bilingual documentation

English | [中文](README.zh.md)

Lemma's documentation is maintained in English and Simplified Chinese. This page defines the pairing contract, its check, and its scope, and the translation of GitHub issues and pull requests; [glossary.yaml](../glossary/glossary.yaml) (rendered in [docs/glossary/README.md](../glossary/README.md#terminology)) is the terminology source of truth.

## The pairing contract

- **Both languages carry equal authority.** A document may be written in either language first, and the counterpart is translated from it. The two files say the same thing.
- **A pair is three sibling files.** The English `foo.md`, the Chinese `foo.zh.md`, and a consistency record `foo.i18n.yaml` sit in the same directory. A commit that changes one side updates the other side and the record.
- **The consistency record.** `foo.i18n.yaml` holds one entry per heading section. The key is the section's English heading-slug path (`/` for text before the first heading; a repeated path gets `~2`, `~3`, …), and the entry holds a hash of the section's English text and of its Chinese text, code blocks included:

  ```yaml
  /bilingual-documentation/the-pairing-contract:
    en: 0b5c1e0e3f1a2d47
    zh: 9a4e8c2f71d03b65
  ```

  Section `i` of one side corresponds to section `i` of the other. Edits to different sections change separate record lines, so a record conflicts in a merge only when both branches changed the same section; resolve the Markdown, then re-record the pair. Recording a pair states that its two sides say the same thing at these exact contents.
- **Language switcher.** The line after the H1 is `English | [中文](foo.zh.md)` in the English file and `[English](foo.md) | 中文` in the Chinese file.
- **Structure mirrors the counterpart.** Heading levels and order, list kinds and item counts, table rows and columns, and link targets match one to one. Code blocks match line for line; only comments may be translated. Links from a Chinese file to a paired document target its `.zh.md` side.

## The check

`just docs-pairing-check` checks every pair:

1. Every document in scope has its counterpart and its record.
2. Both sides have the same heading levels in the same order.
3. The record equals the one computed from the current contents, so a change to either side that has not been re-recorded fails.
4. Single-file excluded documents have no `.zh.md` and no `.i18n.yaml`; generated pairs have no `.i18n.yaml`.

`just docs-pairing-check <file>...` checks only the named pairs; any file of a pair names it. Spec CI runs the full check.

The check compares hashes and heading structure only. A recorded pair can still differ in meaning, terminology, lists, tables, or links; confirm those before recording.

## Updating a pair

1. Run `just docs-brief`, or `just docs-brief <file>...` for named pairs. For each pair out of sync it prints a translation brief. When one side changed some sections, the brief holds each changed section's last committed source text that matched the record, its current source text, the current counterpart text with line numbers, and the [terminology](../glossary/README.md#terminology) rows the change touches. A new pair, an unrecorded pair, a change on both sides, or added and removed sections get a whole-document brief instead.
2. Edit the counterpart. Change only what the source change covers, and keep the reviewed wording elsewhere.
3. Record the pair with `just docs-pairing <file>`, then check it with `just docs-pairing-check <file>`. `just docs-pairing --all` records every pair at once.

## Scope and exclusions

**Scope**: human-facing Markdown documentation — `README.md` files (outside `.agents/skills/`) and `docs/`.

**Excluded** (never recorded with `.i18n.yaml`):

- All `AGENTS.md` files (root and subtree), which are English-only agent instructions.
- Everything under `.agents/skills/` (`README.md`, `SKILL.md`, and `references/`), which tools and agents consume verbatim in English.
- Generated files, including [docs/glossary/README.md](../glossary/README.md) and `docs/glossary/README.zh.md` (generated from [glossary.yaml](../glossary/glossary.yaml) and verified by `just glossary-check`).

## GitHub issues and pull requests

The [Translation workflow](../../.github/workflows/translation.yml) keeps issue and pull request titles, bodies, and comments in both English and Chinese (preserving fenced code blocks, inline code, and URLs, and following the terminology table in [docs/glossary/README.zh.md](../glossary/README.zh.md#术语译法)):

- **Authoring and edits:** items may be written in English, Chinese, or another language; the workflow keeps the title and main body in English and places the Chinese version in a collapsed `🌐 中文` block below a divider. Editing the main English side regenerates both sides and overwrites changes inside the collapsed block; editing only the `🌐 中文` block updates the English side from it.
- **Triggers:** creating or editing an issue, pull request, or comment translates that item (skipping bot authors). Pull requests opened from forks are translated when a maintainer dispatches `gh workflow run translation.yml`, which syncs all open items.
- **Configuration:** set the Actions variables `TRANSLATE_BASE_URL` (base URL of an OpenAI-compatible API; the script appends `/chat/completions`) and `TRANSLATE_MODEL`, plus the Actions secret `TRANSLATE_API_KEY`. The workflow always runs `scripts/github-translation/` from the default branch.
