# Adapting an external component

Follow these steps in order when a component, snippet, or motion recipe comes from outside the repository.

1. **Admit the license.** Read the SPDX identifier of the exact source commit. Continue only with MIT, Apache-2.0, BSD, or ISC, and preserve the notice the license requires for copied code. Stop and report on a copyleft, proprietary, or missing license.
2. **Compare before adding.** Check the installed `@base-ui/react` types and the existing components under `web/src/ui/` and their callers. Extend an existing component when it covers the behavior, and stop when no caller needs the addition.
3. **Extract the minimum.** Take only the element structure, keyboard and pointer behavior, and motion recipe the caller needs. Leave out unused variants, wrapper components, and new dependencies.
4. **Translate the styling.** Bind every color, radius, and text size to a Lemma role from [design/README.md](../../../../design/README.md), and every width and gap to [Page widths and spacing](web-base-ui.md#page-widths-and-spacing). Remove:
   - borders on resting controls and card frames around page sections
   - `ring-3` focus halos, replaced by the focus recipe in [web-base-ui.md](web-base-ui.md#focus-outlines)
   - `dark:` overrides, since roles switch with the theme
   - `before:` highlights and bevels
   - control sizes that grow below a 640px viewport, since a narrow desktop window still uses a pointer
5. **Record the motion.** Write down the state pair, transitioned properties, amplitudes, easing, enter and exit durations, and transform origin, then map them to one of the [recipes](web-base-ui.md#recipes) and the `motion` tokens or, on Android, to a `MotionScheme` function.
6. **Verify.** Run `oxlint` and the unit tests, then check keyboard and pointer states, a popup closed while it opens, reduced motion, `prefers-contrast: more`, and `forced-colors: active`.
7. **Report.** List the source and commit, the adopted parts, and the rejected parts with the reason for each.

## Reference baseline for the web

Compare a web component with the Base UI edition of shadcn/ui in its Rhea style, and an agent component with shadcn/ui AI Elements. Both are MIT. Their structure matches Lemma's controls: borderless weak fills and heights of 24, 28, and 32px. Map their parts and styling as follows:

| Upstream part or style                                      | Lemma counterpart                                                                 |
| ----------------------------------------------------------- | --------------------------------------------------------------------------------- |
| `Item` with media, content, and actions                     | `ListRow` with `leading`, `title`, `description`, `meta`, and `actions`           |
| `Trace` of `TraceLine` rows inside a `TraceCollapsible`     | `Disclosure` with `ListRow` children                                              |
| `TraceLine status="running"` with the `shimmer` utility     | `shimmer-text`, which keeps its contrast by moving between two text roles         |
| `TraceLine` icon                                            | Verb text in `leading`                                                            |
| `Message` and `Bubble`                                      | `Message`; only the question has a bubble                                         |
| Prompt Input, an `InputGroup` with block addons             | `ComposerFrame` with `dock`, `status`, `input`, `footerStart`, and `footerEnd`    |
| `rounded-2xl` controls and 24px dialog corners              | `rounded-md` buttons, `rounded-lg` fields and popovers, `rounded-xl` dialogs      |
| `outline` button with a border                              | `Button variant="outline"`, a `fill` without a border                             |
| `animate-in` and `animate-out` with `zoom-95`               | The popup recipe with `scale-98` or `scale-97`                                    |
| Pressed translation by 1px                                  | `selected` fill and `motion-safe:active:scale-98`                                 |

The registry examples take AI SDK message parts. Lemma computes the same view state in `crates/lemma-surface`, so pass its fields as explicit props.
