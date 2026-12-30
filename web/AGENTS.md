# AGENTS.md — Web client

Supplements [AGENTS.md](../AGENTS.md); TypeScript and component rules also govern [desktop/](../desktop/AGENTS.md). Layers import only earlier ones (`ui` / `i18n` / `platform` / `surface` / `rpc` → `store` → `features` → `app`), and sibling `src/features/<domain>/` directories never import each other; `.oxlintrc.json` and `just source-check` enforce these boundaries along with `store.ts`-only RPC calls, semantic Tailwind tokens, direct `@/ui/*` and `lucide-react/icons/*` imports, and `className`/`style` prop bans.

## Architecture and styling

- **Platform boundary:** reach desktop capabilities only through `src/platform/`.
- **Surface boundary:** load and call `surface.wasm` only through `src/surface/`; compute session view state in `crates/lemma-surface` instead of in stores, hooks, or components ([architecture.md](../docs/architecture.md#crate-layers)).
- **Feature layout:** `src/features/<domain>/` exports its components, hooks, and store modules directly without an `index.ts` barrel, centralizes RPC calls and wire-to-view mapping in `store.ts`, stays independent of sibling features, and takes route paths as props instead of naming routes; `src/app/` imports feature modules directly from `@/features/<domain>/...` and owns routing, page shells, and cross-feature composition, while shared primitives and i18n keys live in `src/ui/`, `src/i18n/`, or `src/store/`.
- **UI changes:** follow [lemma-ui](../.agents/skills/lemma-ui/SKILL.md); color role bindings of shared components live in [design/README.md](../design/README.md#component-roles).
- **UI and strings:** import shared controls directly from `@/ui/{primitives,composites,hooks,lib}/*` and individual icons as default exports from `lucide-react/icons/<name>` (root `lucide-react` is confined to `web/src/ui/primitives/icon-provider.tsx`), compose settings pages from `SettingsPage`/`SettingsSection`/`SettingsField`/`SettingsRow`, and route all user-facing strings through `i18n/` ([i18n/README.md](../i18n/README.md)).
- **Boot sync:** `index.html` boot markup mirrors `src/app/shell/SplashScreen.tsx` and changes together with it.

## Components and state

- **Spacing ownership:** parents own outer margin, `gap`, and empty-child conditional mounting; components own only internal padding and content spacing.
- **Single workflow per component:** split distinct workflows (create vs. edit) into separate components instead of `mode` props; extract stateful logic into hooks and pure logic into functions.
- **Explicit props and unions:** keep props required unless callers omit them, type element spreads with `Pick<>` (never `Omit<>`), and model multi-state outcomes and workflows as discriminated unions (`Loadable<T>`, view states) handled by a `switch` that names every case and omits `default`. Give an async action whose view can be closed or replaced an attempt ID and compare it on completion, so that a late RPC reply leaves the newer view untouched.
- **Store loading and render derivation:** load daemon data via `store.ts` and `createLoadedHook`, gate stateful forms on `data` (`Loadable<T>`) with `Skeleton` (passing `key` only when entity switches discard drafts), derive computed values during render rather than in `useEffect`, and trigger mutations/navigation/toasts in event handlers.
- **Effects and memoization:** reserve `useEffect` for external systems with symmetric cleanup (never wrapped in a custom hook; use `useSyncExternalStore` for rendered subscriptions); add `useMemo`/`useCallback` only for measured cost or required referential stability.
