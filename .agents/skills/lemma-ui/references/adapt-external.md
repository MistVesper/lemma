# Adapting an external component

Follow these steps in order when a component, snippet, or motion recipe comes from outside the repository.

1. **Admit the license.** Read the SPDX identifier of the exact source commit. Continue only with MIT, Apache-2.0, BSD, or ISC, and preserve the notice the license requires for copied code. Stop and report on a copyleft, proprietary, or missing license.
2. **Compare before adding.** Check the installed `@base-ui/react` types and the current exports and callers of `@/ui`. Extend an existing component when it covers the behavior, and stop when no caller needs the addition.
3. **Extract the minimum.** Take only the element structure, keyboard and pointer behavior, and motion recipe the caller needs. Leave out unused variants, wrapper components, and new dependencies.
4. **Translate the styling.** Bind every color, radius, and text size to a Lemma role from [design/README.md](../../../../design/README.md). Remove:
   - borders on resting controls and card frames around page sections
   - `ring-3` focus halos, replaced by the focus recipe in [web-base-ui.md](web-base-ui.md#focus-outlines)
   - `dark:` overrides, since roles switch with the theme
   - `before:` highlights and bevels
   - control sizes that grow below a 640px viewport, since a narrow desktop window still uses a pointer
5. **Record the motion.** Write down the state pair, transitioned properties, amplitudes, easing, enter and exit durations, and transform origin, then map them to the `motion` tokens or, on Android, to a `MotionScheme` function.
6. **Verify.** Run `oxlint` and the unit tests, then check keyboard and pointer states, a popup closed while it opens, reduced motion, `prefers-contrast: more`, and `forced-colors: active`.
7. **Report.** List the source and commit, the adopted parts, and the rejected parts with the reason for each.
