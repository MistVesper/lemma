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
- `web/.oxlintrc.json` rejects fills, borders, corners, shadows, focus and interaction styles, motion, raw controls, and gaps outside the four steps in `web/src/features/` and `web/src/app/`. Compose or extend a shared component from `@/ui/primitives/*` or `@/ui/composites/*` for them.
- Compose triggers and polymorphic elements with the Base UI `render` prop, such as `render={<Button variant="outline" />}`, and never introduce an `asChild` prop.
- Import shared UI controls directly from `@/ui/{primitives,composites,hooks,lib}/*` (avoiding internal primitives restricted by `web/.oxlintrc.json`) and individual icons as default exports from `lucide-react/icons/<name>` (root `lucide-react` stays confined to `web/src/ui/primitives/icon-provider.tsx`). Export a component in the change that adds its first caller; `just deadcode-check` rejects unused exports.

## Choosing a component

| Need                                                  | Component                                                                       |
| ----------------------------------------------------- | ------------------------------------------------------------------------------- |
| Button that shows only an icon                        | `IconButton`; its `label` is the accessible name and the tooltip                |
| Button that opens details about muted metadata        | `Button variant="quiet"` as the `PopoverTrigger`                                |
| Row of a list, with or without buttons at its end     | `ListRow`; a button with `onClick`, a label with `render`; others in `actions`  |
| Row of a `role="tree"` container                      | `TreeItem`                                                                      |
| Tag, code identifier, or removable chip               | `Badge`                                                                         |
| State marker beside text                              | `StatusDot`                                                                     |
| Section that expands in place                         | `Disclosure`, or `SidebarGroupHeader` in the sidebar                            |
| Section of a drawer, dialog, or parameter pane        | `PaneSection`                                                                   |
| Bordered container                                    | `Surface`: `card` in a dialog, `inset` list or link, `floating` controls        |
| List or pane that scrolls                             | `ScrollArea`                                                                    |
| Plain command output or failure detail                | `CodeOutput`                                                                    |
| Filter with exactly one choice                        | `ToggleGroup`                                                                   |
| Single choice from a popup list                       | `Select`; `width` sizes the trigger, and `id` or `aria-label` names it          |
| Switch between views of one item                      | `Tabs`; its pill slides, and `entering` on a `TabsTab` fades in an added tab    |
| Icon that informs without an action                   | `IconHint`                                                                      |
| Ticks that jump to parts of a long scroll             | `ScrollOutline`                                                                 |
| Failed load with a retry                              | `LoadFailure` from `web/src/store/` around a `FailureNotice`                    |
| One line of text that can overflow                    | `TruncatedText`; it takes focus and shows a tooltip only while truncated        |
| Two icons of one button that trade places             | `IconSwap`                                                                      |
| Confirmation before a deletion or a reset             | `ConfirmDialog`                                                                 |
| Fields saved together once the focus leaves them      | `CommitUnit`; the page queues their save in `useAutoSave`                       |
| Status of the automatic saves of a page               | `AutoSaveStatus` from `web/src/store/`, which draws `SaveStatusPill`            |
| Question, reply, and reply actions                    | `Message`                                                                       |
| Message input with its notices, status, and controls  | `ComposerFrame` holding a `Textarea`                                            |
| Dialog with tabs that edits one item                  | `EditorDialogLayout` inside a `DialogContent` of size `xl`                      |
| Name and value rows below a header band               | `PaneTable` holding `PaneTableRow`s; `PaneTableExit` collapses a removed row    |
| Switch with details that toggles as a whole           | `SwitchRow`                                                                     |
| Request field path                                    | `WirePath`                                                                      |
| Range of a number beside its field                    | `RangePopover`, whose outlined button shows the range and opens its bounds      |
| Default wire value whose options can be dropped       | `WireOptionMenu`; `WireValueSelect` when the options are fixed                  |

Give every `Dialog`, `AlertDialog`, `Sheet`, and detail `Popover` an accessible name through its title part (`DialogTitle`, `AlertDialogTitle`, `SheetTitle`, `PopoverTitle`) or a labelled heading.

Show details that a user reads or copies in a `Popover`, which opens on click and from the keyboard. A tooltip only names or completes its trigger, so a button always performs an action.

## Tone and lines

Decide between a tonal step and a line by what the edge separates:

| Edge                                                                  | Treatment                                                               |
| --------------------------------------------------------------------- | ----------------------------------------------------------------------- |
| Sidebar against page, or a header band against the body of its frame  | `surface-low` beside `canvas` or `surface`                              |
| Resting, hovered, and pressed control                                 | `fill`, `hover`, `selected`; no border                                  |
| Tag or user message bubble                                            | `fill`; no border                                                       |
| Composer, code or output block, Markdown table                        | 1px `border`                                                            |
| Session-tree rail, pane divider, band inside a frame                  | 1px `border`                                                            |
| Popover, menu, select list, dialog, tooltip, snackbar                 | 1px `outline` with an overlay or modal shadow                           |
| Save status pill at the top center of the settings pane               | `surface-high`, 1px `outline`, and `shadow-overlay`                     |
| Page sections and list rows                                           | Spacing alone                                                           |

In the light theme `surface` equals `canvas`, so a raised container on the page needs its line. In the dark theme `surface` and `surface-low` differ by only three steps of each channel, so a band also carries a `border` line at its edge.

## Fills

| Control                             | Rest                                | Hover or focus                                    | Press                |
| ----------------------------------- | ----------------------------------- | ------------------------------------------------- | -------------------- |
| Text field                          | `border border-transparent bg-fill` | `hover:bg-hover focus:bg-hover`                   | None                 |
| Secondary button, select trigger    | `border-transparent bg-fill`        | `hover:bg-hover focus-visible:bg-hover`           | `active:bg-selected` |
| Ghost button, sidebar row, list row | Transparent                         | `hover:bg-hover focus-visible:bg-hover`           | `active:bg-selected` |
| Button inside a hovered list row    | Transparent                         | `selected`, one step above the `hover` of the row | `active:bg-selected` |

- Keep the transparent border on text fields so that `aria-invalid:border-danger` does not move the content.
- Use `focus:` on text fields. Browsers match `:focus-visible` on a clicked text field, so the two variants behave alike there.
- Place controls on `canvas` or `surface`. In the dark theme `fill` is nearly equal to `surface-high`.

## Page widths and spacing

| Shell                                                 | Width                                                                                       |
| ----------------------------------------------------- | ------------------------------------------------------------------------------------------- |
| `SessionStage`, `NewSessionStage`                     | 768px (`max-w-192`), with a 720px text column in `SessionStage`                             |
| `SettingsPage` without `index`                        | 840px (`max-w-210`), which leaves a `split` section 576px beside its aside                  |
| `SettingsPage` with `index`                           | 1040px (`max-w-260`): 220px sticky index, 40px gap, ~716px detail, and side padding         |

- Compose the detail of an indexed page from `SettingsSection layout="stacked"`; the `split` layout spends 176px of a single-column page on its aside.
- `SettingsField` puts the control beside the text from a 576px section (`@xl/settings-section`): at least 280px for the label and description, and 280–352px for the control. A narrower section stacks the text above a full-width control. `align="top"` is for compact controls, such as a switch, which stay beside the text while it keeps 280px.
- Query the container, not the viewport, for field layout. The sidebar and the index change the width of a section without changing the viewport.
- Use four gaps: `gap-1` (4px) between a title and its description, `gap-2` (8px) inside a row, `gap-4` (16px) between form groups and around dialog sections, and `gap-6` (24px) between page sections and turns.
- Give setting and model rows `py-3`. Adjacent rows then sit 24px apart and need no divider.
- Align the text of stacked bands to one left edge. In `ComposerFrame` the dock, run status, input text, and first footer icon all start 16px from the frame.

## Scroll areas

- Choose `fade` explicitly. `fade` softens the content over 14px at each edge that hides more of it, and the width shrinks with the remaining distance. Pass `fade={false}` around sticky content and diagnostic text.
- Bound the height on `ScrollArea` with a fixed height, a `max-h-*`, or `flex-1`, and put padding on a child element.
- Pass `tabIndex: -1` in `viewportProps` when the list manages focus itself, together with its `role`, `id`, and label. Otherwise the viewport is a tab stop while it overflows.
- The fade is off with `prefers-contrast: more` and `forced-colors: active`. The root draws the focus outline of the viewport, because a mask also dims outlines.
- Keep the fade off popups that scroll as a whole: it would also dim their border and shadow.

## Brand marks

| `Wordmark` size | Height | Place                          |
| --------------- | ------ | ------------------------------ |
| `default`       | 18px   | Sidebar navigation             |
| `splash`        | 24px   | Splash screen and boot markup  |
| `hero`          | 40px   | Empty stage above the composer |

The capitals of `hero` are about 28px high, roughly 1.75 times the 16px reading size. Use one `hero` mark per page.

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
- Use `-outline-offset-2` for full-width rows inside a container that clips its overflow, such as `ListRow` in a `ScrollArea`, and repeat it as `forced-colors:focus-visible:-outline-offset-2`, because `outline-hidden` sets an offset of 2px in that mode.
- On a wrapper that shows the focus of an inner field, replace `focus-visible:` with a `has-` variant for that field and set `outline-none` on the field itself.
- `outline-none` is allowed on containers that receive focus only from code, such as dialog popups.

## Base UI state selectors

- **Open trigger:** `data-popup-open`. `aria-expanded` also matches disclosures that have no popup.
- **Open disclosure:** `data-panel-open` on the `CollapsibleTrigger`.
- **Highlighted menu or select item:** `data-highlighted`, which covers pointer and keyboard.
- **Current row:** `data-active`.
- **Actions revealed in a row:** `group-has-focus-visible` and `group-has-data-popup-open`. `group-focus-within` stays active after a mouse click.
- **Busy button:** `loading` keeps the button focusable through `focusableWhenDisabled`, so it matches `aria-disabled:` instead of `disabled:`.

## Anchored popups

- Leave `side` at `bottom` for menus and pickers. The Base UI `Positioner` flips the popup to `data-side="top"` when the space below is too small, which happens when the composer is docked at the bottom of a session.
- Never pass `side="top"` from a control that a vertically centered stage also uses. There the popup would cover the input and the brand mark.
- Cap a scrolling list inside a popup by viewport height, as `AnchoredPicker` does with `max-h-[min(18rem,28vh)]`. A list capped only in `rem` outgrows the space below a centered composer and flips over the input.
- Pass `sideOffset={16}` to popups that open from the composer footer.
- Rotate the trigger's chevron by 180° while `data-popup-open` is set, over `duration-fast` with `ease-enter`.
- Let pointer and keyboard share one active option. `AnchoredPicker` moves `activeIndex` on pointer movement and styles only `data-active`.

## Motion

Use CSS only; the client has no JavaScript animation runtime. `ease-enter` is `cubic-bezier(0.22, 1, 0.36, 1)`, a deceleration without overshoot.

- Keep popup transitions in `web/src/ui/primitives/`; `ENCAPSULATED_COMPONENT` also matches the `-style:` of these variants in other components.
- Set `origin-(--transform-origin)` on anchored popups, and add `data-instant:transition-none` and `data-[side=none]:transition-none`.
- Animate `Collapsible` height through `--collapsible-panel-height`.
- List the transitioned properties; oxlint rejects `transition-all`.
- Add `motion-reduce:transition-none`. For a pressed scale use `motion-safe:`, because a `motion-reduce:` override has lower specificity than `not-aria-[haspopup]:active:scale-98`. Utilities in `web/src/ui/styles/motion.css` declare their animation inside `prefers-reduced-motion: no-preference`, so they need no override.

### Recipes

1. **Popup.** Transition `opacity` and `scale` between `data-starting-style` and `data-ending-style`. A transition continues from the current value when the popup reverses; a keyframe animation restarts. Menus, selects, pickers, and tooltips scale from 0.98 over `duration-fast` and leave over `duration-quick`. Dialogs scale from 0.97 over `duration-base` and leave over `duration-fast`.
2. **Content swap.** When a state change replaces the icon or label of a button, dissolve between the two over `duration-base`: `opacity: 0`, `blur(2px)`, and `scale(0.85)` to none. `IconSwap` keeps both icons mounted, so the swap reverses midway. Content that enters without a counterpart, such as reply actions, starts from `translateY(3px)` in `stagger-children`.
3. **Text shimmer.** Wrap the text of work in progress in `ShimmerText`: a running step, the summary of a turn that has one, and the run status. The light crosses the text every 1.7s. Reduced motion and forced colors show plain text. Clear `active` once the work ends, and keep a text that says what runs.
4. **Drawn check.** `DrawnCheck` draws its stroke over 260ms after 40ms (`stroke-dasharray: 1`, `stroke-dashoffset` from 1 to 0) each time it mounts. Use it for copy confirmations and selected options.
5. **Switch press.** While pressed, the thumb widens from 16px to 19px toward the free side over `duration-fast`. Its `translate` runs over `duration-slow` with `ease-enter`.
6. **Row removal.** Remove the data at once and let an inert copy of the row collapse from `grid-rows-[1fr]` to `grid-rows-[0fr]` over `duration-base`, starting from `starting:` variants; drop the copy on `transitionend`.
7. **Highlight.** Fade the background and text color of interactive rows over `duration-fast`. In a segmented toggle, move one pill between the segments with a `translate` and `width` transition over `duration-base` instead of recoloring each segment.

## Automatic saves

- The pill floats `top-3` in the settings pane, inside the `SaveStatusHost` of `SettingsLayout`, and `AppToaster` shows toasts at `bottom-right`, so the two never meet.
- A save shorter than 150ms goes straight to `saved`. `saving` stays at least 350ms once it shows, and `saved` stays 3 seconds after the last save. `web/src/store/save-queue.ts` owns these times.
- Show refused fields beside their controls, and every other failure in the popover of the pill.
- Keep fields enabled while a save runs, because disabling a field drops its focus.

## Agent trace

`StepTimeline` shows the steps of a turn as lines instead of cards:

- One quiet `Disclosure` line summarizes the steps, with the step count in `meta`. It starts closed, and only the user opens or closes it.
- Each step is one `ListRow` that opens its detail: the verb in `leading`, the argument in `title`, and the backend, failure, or duration in `meta`. Set paths, commands, and queries in the code font and prose in the interface font.
- Name a failure in text with the `warning` color. A collapsed summary names a failure only while no later call fixed it.
- Steps have no frame, fill, or status icon at rest.

## Tooltips

`web/src/app/shell/AppTooltipProvider.tsx` sets `delay={500}`, `closeDelay={0}`, and `timeout={400}`: the first tooltip waits 500ms, and a neighbor hovered within 400ms of the last close opens at once. `TooltipProvider` has no delay default of its own, so tests that expect a tooltip on hover pass `delay={0}`.

## Verification

- Run `just web-lint-check` and the tests of the component and its callers.
- Check hover, focus, press, open, disabled, and invalid states in both themes, then repeat focus with `prefers-contrast: more` and `forced-colors: active`.
- Close a popup while it opens and confirm that opacity and scale do not jump.
- Measure layout in a browser at 1280×860 and 640×800: an open popup covers neither the input nor the brand mark, side-by-side descriptions keep 280px, and `document.documentElement.scrollWidth` stays within the viewport.
