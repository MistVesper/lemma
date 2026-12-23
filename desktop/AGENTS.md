# AGENTS.md — Desktop shell

Supplements [AGENTS.md](../AGENTS.md) and [web/AGENTS.md](../web/AGENTS.md).

- **Renderer reuse:** the Electron renderer builds directly from `web/`; make all UI edits in `web/`.
- **Engine host:** `src/engine.ts` runs `lemma-napi` in an Electron utility process (`src/engine-host.ts`) that listens on no network port. The app page asks for a connection through `window.lemmaDesktop`; `src/main.ts` accepts only the main frame of the window on `app://lemma` and gives the page and the engine host the two ends of a `MessageChannelMain`, which `src/preload.ts` hands over in a window message. Only `web/src/platform/` uses the bridge and the port.
