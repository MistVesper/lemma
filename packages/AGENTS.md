# AGENTS.md — Shared packages

Supplements [AGENTS.md](../AGENTS.md) and [web/AGENTS.md](../web/AGENTS.md).

- **Source-only `@lemma/<dir>` packages:** exported directly via `package.json` `exports` with no build step; `@lemma/ui` components hold no hardcoded text and receive all visible strings and accessible labels as props ([ui/README.md](ui/README.md)).
- **Admission rule for `@lemma/ui`:** move a component into `ui/` only when it requires a web lint exemption, direct access to an underlying UI primitive library, or reuse across multiple features; pass domain elements via slots.
