# Web and desktop components

Applies to `web/src/`, which the desktop renderer also uses. Read [web/AGENTS.md](../../../../web/AGENTS.md) first. Components build on `@base-ui/react` 1.9.0 and Tailwind CSS v4; the installed `.d.ts` files, including each part's `*DataAttributes.d.ts` and `*CssVars.d.ts`, define the available props, attributes, and variables.

## Where a change belongs

| Location                    | Holds                                                             | `className` and `style` props |
| --------------------------- | ----------------------------------------------------------------- | ----------------------------- |
| `web/src/ui/primitives/`    | One styled Base UI or HTML element per part, without product text | Accepted                      |
| `web/src/ui/composites/`    | A fixed arrangement of primitives with explicit props             | Rejected                      |
| Feature and app components  | Page layout, data, and translated strings                         | Rejected                      |

- Edit a primitive when every caller needs the change, add a composite when callers repeat an arrangement, and keep one-off layout in the page.
- `just source-check` rejects `className` and `style` props outside `web/src/ui/primitives/` (`ENCAPSULATED_COMPONENT`).
- Export a component from `web/src/ui/index.ts` in the change that adds its first caller; `just deadcode-check` rejects unused exports.

## Fills

| Control                             | Rest                                | Hover or focus                                    | Press                |
| ----------------------------------- | ----------------------------------- | ------------------------------------------------- | -------------------- |
| Text field                          | `border border-transparent bg-fill` | `hover:bg-hover focus:bg-hover`                   | None                 |
| Secondary button, select trigger    | `border-transparent bg-fill`        | `hover:bg-hover focus-visible:bg-hover`           | `active:bg-selected` |
| Ghost button, sidebar row           | Transparent                         | `hover:bg-hover focus-visible:bg-hover`           | `active:bg-selected` |

- Keep the transparent border on text fields so that `aria-invalid:border-danger` does not move the content.
- Use `focus:` on text fields. Browsers match `:focus-visible` on a clicked text field, so the two variants behave alike there.
- Place controls on `canvas` or `surface`. In the dark theme `fill` is nearly equal to `surface-high`.

## Focus outlines

Every interactive control carries this recipe:

```text
focus-visible:outline-hidden
contrast-more:focus-visible:outline-2 contrast-more:focus-visible:outline-solid
contrast-more:focus-visible:outline-offset-2 contrast-more:focus-visible:outline-text
```

- `outline-hidden` removes the browser outline and, under `forced-colors: active`, sets a transparent 2px outline that the browser paints in a system color. `outline-none` leaves no outline in that mode.
- Keep the `focus-visible:` prefix. Without it, forced colors outline every control at rest and focus is no longer distinguishable.
- Keep `outline-solid`. Both `outline-hidden` and `outline-none` set `--tw-outline-style: none`, and `outline-2` reads that variable, so the outline stays invisible without it.
- On a wrapper that shows the focus of an inner field, replace `focus-visible:` with a `has-` variant for that field and set `outline-none` on the field itself.
- `outline-none` is allowed on containers that receive focus only from code, such as dialog popups.

## Base UI state selectors

- **Open trigger:** `data-popup-open`. `aria-expanded` also matches disclosures that have no popup.
- **Highlighted menu or select item:** `data-highlighted`, which covers pointer and keyboard.
- **Current row:** `data-active`.
- **Actions revealed in a row:** `group-has-focus-visible` and `group-has-data-popup-open`. `group-focus-within` stays active after a mouse click.
- **Busy button:** `loading` keeps the button focusable through `focusableWhenDisabled`, so it matches `aria-disabled:` instead of `disabled:`.

## Motion

- Keep popup transitions in `web/src/ui/primitives/`; `ENCAPSULATED_COMPONENT` also matches the `-style:` of these variants in other components.
- Animate popups with CSS transitions between `data-starting-style` and `data-ending-style`. A transition continues from the current value when the popup reverses; a keyframe animation restarts.
- Menus, selects, pickers, and tooltips scale from 0.98 over `duration-fast` and leave over `duration-quick`. Dialogs scale from 0.97 over `duration-base` and leave over `duration-fast`.
- Set `origin-(--transform-origin)` on anchored popups, and add `data-instant:transition-none` and `data-[side=none]:transition-none`.
- Animate `Collapsible` height through `--collapsible-panel-height`.
- List the transitioned properties; oxlint rejects `transition-all`.
- Add `motion-reduce:transition-none`. For a pressed scale use `motion-safe:`, because a `motion-reduce:` override has lower specificity than `not-aria-[haspopup]:active:scale-98`.

## Tooltips

`web/src/app/shell/AppTooltipProvider.tsx` sets `delay={500}`, `closeDelay={0}`, and `timeout={400}`: the first tooltip waits 500ms, and a neighbor hovered within 400ms of the last close opens at once. `TooltipProvider` has no delay default of its own, so tests that expect a tooltip on hover pass `delay={0}`.

## Verification

- Run `just web-lint-check` and the tests of the component and its callers.
- Check hover, focus, press, open, disabled, and invalid states in both themes, then repeat focus with `prefers-contrast: more` and `forced-colors: active`.
- Close a popup while it opens and confirm that opacity and scale do not jump.
