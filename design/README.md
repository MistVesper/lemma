# Design tokens

English | [中文](README.zh.md)

## Summary

`design/` is the single source of truth for colors, corner radii, typography scale, and motion tokens across web, desktop, and Android. [`tokens.json`](tokens.json) defines the values and [`gen-tokens.ts`](../scripts/design-token/gen-tokens.ts) (`just design-gen`) generates the three platform outputs.

## Format and color roles

`tokens.json` follows the [W3C Design Tokens Community Group format](https://www.designtokens.org/tr/drafts/format/) (`$value` on tokens, `$type` inherited from groups):

- Palette colors are static `#rrggbb` or `#rrggbbaa` values; `light` and `dark` define matching semantic color roles referencing palette entries.
- `radius` and `typography` dimensions use pixel units (`lineHeight` is a pixel dimension rather than a unitless multiplier); font families stay with each client.
- `motion` holds millisecond durations and cubic Bézier `[x1, y1, x2, y2]` easings (consumed by web only).

Neutrals form a low-chroma, cool-biased ladder: red and green are equal and blue is slightly higher, except for pure white in the light theme. Color roles fall into five families:

- **Surfaces:** `canvas` (page and desktop window), `surface-low` (sidebars, grouped settings pages, code-block and composer status headers, save bars, web and desktop sheets, and cards nested in dialogs), `surface` (cards, composer, code-block body, drawers, and web and desktop dialogs), `surface-high` (popovers, menus, tooltips, checkboxes, and Android dialogs, sheets, inputs, and secondary buttons), and `fill` (user message bubbles, inline code, tags, table headers, unchecked switch tracks, and web and desktop inputs and secondary buttons).
- **Interaction:** `hover` (hover and pressed highlight), `selected` (only the active list row or chip), `primary`/`on-primary` (high-emphasis actions and checked switches).
- **Text:** `text`, `text-secondary` (descriptions, metadata, inactive navigation), `text-tertiary` (captions, timestamps, placeholders, line numbers).
- **Lines:** `border` (dividers and card borders), `outline` (popovers, menus, dialogs, tooltips, checkboxes, selected chips, scrollbars, Android inputs and secondary buttons, and, at reduced opacity, resting web and desktop inputs and secondary buttons).
- **Status, brand, and overlay:** `brand` (links, caret, focus ring, live and branch indicators), `completion` (end-of-reply marker), `success`, `warning`, `danger`, `scrim` (modal backdrop), `shadow` (elevation).

**Contrast standard:** in both themes, [`check-contrast.ts`](../scripts/design-token/check-contrast.ts) enforces the following during `just design-gen`, and [`read-theme.ts`](../scripts/design-token/read-theme.ts) rejects any unreferenced palette entry:

- `text`, `text-secondary`, `primary`, `brand`, `danger`, `success`, and `warning` reach at least **4.5:1** on all seven surfaces: `canvas`, `surface-low`, `surface`, `surface-high`, `fill`, `hover`, and `selected`.
- `text-tertiary` reaches at least **4.5:1** on the five static surfaces (`canvas` through `fill`) and **3.8:1** on `hover` and `selected`.
- `on-primary` reaches at least **4.5:1** on `primary`.
- `outline` has a higher contrast against `surface` than `border` does.
- Dark surfaces rise in luminance in the order `canvas`, `surface-low`, `surface`, `surface-high`, `fill`, `hover`, `selected`.

`completion` is for non-text markers and has no contrast requirement.

## Outputs

`just design-gen` validates `tokens.json` before writing three Git-ignored files (client build/lint/test scripts run it automatically; `web/vite.config.ts` also reads `tokens.json` directly for first-paint colors):

| File                                                            | Consumer                                                                                                                             |
| --------------------------------------------------------------- | ------------------------------------------------------------------------------------------------------------------------------------ |
| `web/src/ui/styles/tokens.gen.css`                              | Imported by `web/src/ui/styles/tokens.css` (Tailwind `@theme` radii/typography in `rem`, motion vars, light/dark/preview color vars) |
| `desktop/src/gen/theme-colors.ts`                               | Read by `desktop/src/main-window.ts` (`canvas`, `surfaceLow`, `text` per theme)                                                      |
| `android-native/build/generated/source/tokens/…/LemmaTokens.kt` | Provided through `LemmaTheme` (`LemmaColorScheme`, `LemmaTypography` in `sp`, `LemmaShapes` in `dp`)                                 |

## Brand assets

[`gen-brand.ts`](../scripts/brand/gen-brand.ts) (`just brand-gen`, verified by `just brand-check`) reads the fixed artwork colors in [`brand-geometry.ts`](../scripts/brand/brand-geometry.ts) and writes the committed vector masters (`logo-mark.svg`, `logo-mark-mono.svg`, `hero-banner.svg`), GitHub raster assets (`avatar.png`, `social-preview.png`), and derived client icons (`web/public/favicon.svg`, `desktop/icons/icon.{png,ico,icns}`, and the Android adaptive vectors under `android-native/src/main/res/drawable/`).
