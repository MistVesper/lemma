# AGENTS.md — Desktop shell

Supplements [AGENTS.md](../AGENTS.md) and [web/AGENTS.md](../web/AGENTS.md).

- **Renderer reuse:** the Electron renderer builds directly from `web/`; make all UI edits in `web/`.
- **Loopback engine host:** `src/engine.ts` runs `lemma-napi` in an Electron utility process (`src/engine-host.ts`) serving a loopback HTTP server (`127.0.0.1:<port>`) protected by a per-launch 256-bit Bearer token, and `src/preload.ts` exposes the endpoint and desktop bridge on `window.lemmaDesktop` (consumed only by `web/src/platform/`).
