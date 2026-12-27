---
name: lemma-ui
description: Use when building or changing Lemma UI on web, desktop, or Android — choosing or editing shared components, styling hover, focus, pressed, or open states, adding motion, binding design tokens, or adapting an external component.
---

# Building Lemma UI

[design/README.md](../../../design/README.md) owns color roles, radii, the type scale, and the [component-role bindings](../../../design/README.md#component-roles) shared by every client. This skill covers how each platform implements them. Read the reference that matches the change:

- **Web and desktop:** [references/web-base-ui.md](references/web-base-ui.md)
- **Android:** [references/android-compose.md](references/android-compose.md)
- **A component from another library or repository:** [references/adapt-external.md](references/adapt-external.md)

## Shared rules

- **Reuse first.** Search the shared components and their callers before writing a control. Add a variant only for a named meaning that has a caller in the same change.
- **Bind color roles only.** Literal colors, wallpaper colors, and library baseline colors stay out of components.
- **Divide zones and controls by tone.** Separate page zones with `canvas`, `surface-low`, and `surface`, and fill controls in three steps on a `canvas` or `surface` container: `fill`, then `hover` for hover or focus, then `selected` for press. Controls have no resting border.
- **Bound content and floating layers by line.** A 1px `border` line frames the composer, code and output blocks, and Markdown tables, and draws session-tree rails and pane dividers. A 1px `outline` line frames popovers, menus, dialogs, tooltips, and snackbars.
- **Reveal focus in high-contrast modes.** Fill steps differ by less than 3:1, so every interactive control also shows a `text` outline when the system requests more contrast.
- **Draw interface icons with a 1.75 stroke** on a 24-unit grid. Web icons inherit it from `LucideProvider`; Android icons come from `just icons-gen`.
- **Size columns and focal marks by measure and hierarchy.** Give side-by-side form descriptions at least `280px` of measure, stacking labels above controls in narrower containers, and scale empty-stage brand marks clearly above reading text.
- **Open anchored popups into free viewport space.** Default anchored menus and pickers to open below their trigger with collision flipping so they avoid covering the active input area when space exists on the opposite side, and keep chevron indicators aligned with open state.
- **Make motion interruptible.** A reversed animation continues from the value on screen.

## Platform differences

| Concern         | Web and desktop                         | Android                             |
| --------------- | --------------------------------------- | ----------------------------------- |
| Motion source   | `motion` tokens in `design/tokens.json` | `MaterialTheme.motionScheme`        |
| Press feedback  | `selected` fill and 0.98 scale          | Ripple and corner shape             |
| Control size    | Pointer density, 24–32px                | 48dp minimum touch target           |
| Back navigation | Browser history                         | Predictive back gesture             |

Durations, easings, springs, and control sizes belong to one platform; never copy them to the other.
