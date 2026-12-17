# 设计令牌

[English](README.md) | 中文

## 概述

`design/` 是网页端、桌面与 Android 三端颜色、圆角、字号刻度与动效设计令牌的唯一真源。[`tokens.json`](tokens.json) 定义具体取值，[`gen-tokens.ts`](../scripts/design-token/gen-tokens.ts)（`just design-gen`）生成三端产物。

## 格式与颜色角色

`tokens.json` 遵循 [W3C Design Tokens Community Group 格式](https://www.designtokens.org/tr/drafts/format/)（设计令牌使用 `$value`，分组通过 `$type` 向下继承）：

- `palette` 存放静态 `#rrggbb` 或 `#rrggbbaa` 色值；`light` 与 `dark` 定义一一对应的语义颜色角色并引用色板条目。
- `radius` 与 `typography` 均以像素为单位（`lineHeight` 为像素尺寸而非无单位倍率）；字体族由各端自行定义。
- `motion` 存放毫秒级时长与三次贝塞尔曲线 `[x1, y1, x2, y2]`（仅网页端消费）。

颜色角色分为五类：

- **表面**：`background`、`sidebar`、`surface`、`muted`。
- **文本**：`foreground`、`muted-foreground`、`subtle-foreground`。
- **交互**：`primary`/`primary-foreground`、`accent`、`selected`。
- **状态与品牌**：`brand`、`completion`、`destructive`、`success`、`warning`。
- **其他**：`border`、`input`、`thumb`、`scrim`、`shadow`。

**对比度标准**：在明暗两套主题下，主次文本（`foreground`、`muted-foreground`）、`primary`、`brand` 及文本状态角色（`destructive`、`success`、`warning`）在 `background`、`sidebar`、`surface`、`muted`、`accent` 与 `selected` 上必须达到至少 **4.5:1** 的对比度；`subtle-foreground` 在 `background` 与 `surface` 上必须达到至少 **4.5:1**，在交互表面（`sidebar`、`muted`、`accent`、`selected`）上达到至少 **3.5:1**；`primary-foreground` 在 `primary` 上须达到 **4.5:1**（`completion` 仅用于非文本标记）。[`check-contrast.ts`](../scripts/design-token/check-contrast.ts) 在执行 `just design-gen` 时强制校验该标准，[`read-theme.ts`](../scripts/design-token/read-theme.ts) 同时拒绝任何未被语义角色引用的色板条目。

## 生成产物

`just design-gen` 先校验 `tokens.json` 再写出三个 Git 忽略的文件（各端构建/检查/测试脚本会自动触发；`web/vite.config.ts` 也直接读取 `tokens.json` 用于首屏着色）：

| 文件                                                           | 消费方                                                                                                               |
| -------------------------------------------------------------- | -------------------------------------------------------------------------------------------------------------------- |
| `packages/ui/src/styles/tokens.gen.css`                        | 由 `packages/ui/src/styles/tokens.css` 导入（Tailwind `@theme` 的 `rem` 圆角/字体变量、动效变量及明暗/预览色值变量） |
| `desktop/src/gen/theme-colors.ts`                              | 由 `desktop/src/main-window.ts` 读取（各主题的 `background`、`sidebar`、`foreground`）                               |
| `mobile/shared/build/generated/source/tokens/…/LemmaTokens.kt` | 通过 `LemmaTheme` 提供（`LemmaColorScheme`、`sp` 单位 `LemmaTypography`、`dp` 单位 `LemmaShapes`）                   |

## 品牌资源

[`gen-brand.ts`](../scripts/brand/gen-brand.ts)（`just brand-gen`，由 `just brand-check` 校验一致性）读取 [`brand-geometry.ts`](../scripts/brand/brand-geometry.ts) 中的固定插画色，生成入库的矢量母版（`logo-mark.svg`、`logo-mark-mono.svg`、`hero-banner.svg`）、GitHub 位图资源（`avatar.png`、`social-preview.png`）以及各端派生图标（`web/public/favicon.svg`、`desktop/icons/icon.{png,ico,icns}`，以及 `mobile/androidApp/src/main/res/drawable/` 下的 Android 自适应矢量）。
