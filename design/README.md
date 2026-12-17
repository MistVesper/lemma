# Design tokens

English | [中文](README.zh.md)

## Summary

`design/` is the single source of truth for colors, corner radii, typography scale, and motion tokens across web, desktop, and Android. [`tokens.json`](tokens.json) defines the values and [`gen-tokens.ts`](../scripts/design-token/gen-tokens.ts) (`just design-gen`) generates the three platform outputs.

## Format and color roles

`tokens.json` follows the [W3C Design Tokens Community Group format](https://www.designtokens.org/tr/drafts/format/) (`$value` on tokens, `$type` inherited from groups):

- Palette colors are static `#rrggbb` or `#rrggbbaa` values; `light` and `dark` define matching semantic color roles referencing palette entries.
- `radius` and `typography` dimensions use pixel units (`lineHeight` is a pixel dimension rather than a unitless multiplier); font families stay with each client.
- `motion` holds millisecond durations and cubic Bézier `[x1, y1, x2, y2]` easings (consumed by web only).

Color roles fall into five families:

- **Surfaces:** `background`, `sidebar`, `surface`, `muted`.
- **Text:** `foreground`, `muted-foreground`, `subtle-foreground`.
- **Interaction:** `primary`/`primary-foreground`, `accent`, `selected`.
- **Status and brand:** `brand`, `completion`, `destructive`, `success`, `warning`.
- **Other:** `border`, `input`, `thumb`, `scrim`, `shadow`.

**Contrast standard:** primary and secondary text (`foreground`, `muted-foreground`), `primary`, `brand`, and text status roles (`destructive`, `success`, `warning`) must reach at least a **4.5:1** contrast ratio on `background`, `sidebar`, `surface`, `muted`, `accent`, and `selected` in both themes; `subtle-foreground` must reach at least **4.5:1** on `background` and `surface` and **3.5:1** on interactive surfaces (`sidebar`, `muted`, `accent`, `selected`); `primary-foreground` must reach **4.5:1** on `primary` (`completion` is for non-text markers). [`check-contrast.ts`](../scripts/design-token/check-contrast.ts) enforces this during `just design-gen`, and [`read-theme.ts`](../scripts/design-token/read-theme.ts) rejects any unreferenced palette entry.

## Outputs

`just design-gen` validates `tokens.json` before writing three Git-ignored files (client build/lint/test scripts run it automatically; `web/vite.config.ts` also reads `tokens.json` directly for first-paint colors):

| File                                                           | Consumer                                                                                                                                  |
| -------------------------------------------------------------- | ----------------------------------------------------------------------------------------------------------------------------------------- |
| `packages/ui/src/styles/tokens.gen.css`                        | Imported by `packages/ui/src/styles/tokens.css` (Tailwind `@theme` radii/typography in `rem`, motion vars, light/dark/preview color vars) |
| `desktop/src/gen/theme-colors.ts`                              | Read by `desktop/src/main-window.ts` (`background`, `sidebar`, `foreground` per theme)                                                    |
| `mobile/shared/build/generated/source/tokens/…/LemmaTokens.kt` | Provided through `LemmaTheme` (`LemmaColorScheme`, `LemmaTypography` in `sp`, `LemmaShapes` in `dp`)                                      |

## Brand assets

[`gen-brand.ts`](../scripts/brand/gen-brand.ts) (`just brand-gen`, verified by `just brand-check`) reads the fixed artwork colors in [`brand-geometry.ts`](../scripts/brand/brand-geometry.ts) and writes the committed vector masters (`logo-mark.svg`, `logo-mark-mono.svg`, `hero-banner.svg`), GitHub raster assets (`avatar.png`, `social-preview.png`), and derived client icons (`web/public/favicon.svg`, `desktop/icons/icon.{png,ico,icns}`, and the Android adaptive vectors under `mobile/androidApp/src/main/res/drawable/`).
