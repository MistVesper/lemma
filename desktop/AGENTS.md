# AGENTS.md — Desktop shell

Supplements [AGENTS.md](../AGENTS.md) and [web/AGENTS.md](../web/AGENTS.md).

- **Renderer reuse:** the Electron renderer builds directly from `web/`; make all UI edits in `web/`.
- **Direct engine channel:** `src/engine.ts` runs `lemma-napi` in an Electron utility process, and `main.ts` wires a `MessagePort` directly between that utility process and the renderer (`window.lemmaDesktop` in `src/preload.ts` is consumed only by `web/src/platform/`).
