# 设计令牌

[English](README.md) | 中文

## 概述

`design/` 是网页端、桌面与 Android 三端颜色、圆角、字号刻度与动效设计令牌的唯一真源。[`tokens.json`](tokens.json) 定义具体取值，[`gen-tokens.ts`](../scripts/design-token/gen-tokens.ts)（`just design-gen`）生成三端产物。

## 格式与颜色角色

`tokens.json` 遵循 [W3C Design Tokens Community Group 格式](https://www.designtokens.org/tr/drafts/format/)（设计令牌使用 `$value`，分组通过 `$type` 向下继承）：

- `palette` 存放静态 `#rrggbb` 或 `#rrggbbaa` 色值；`light` 与 `dark` 定义一一对应的语义颜色角色并引用色板条目。
- `radius` 与 `typography` 均以像素为单位（`lineHeight` 为像素尺寸而非无单位倍率）；字体族由各端自行定义。
- `motion` 存放毫秒级时长与三次贝塞尔曲线 `[x1, y1, x2, y2]`（仅网页端消费）。

中性色构成纯灰阶：红、绿、蓝分量相等。颜色角色分为五类：

- **表面**：`canvas`（页面与桌面窗口）、`surface-low`（侧栏、分组设置页、代码块标题栏、输入框状态栏，以及对话框内嵌套的卡片）、`surface`（卡片、输入框面板、代码块正文、抽屉、对话框与面板）、`surface-high`（悬浮的弹出层、菜单、工具提示、提示消息与保存状态胶囊）、`fill`（静息状态的控件、用户消息气泡、行内代码、标签、表头与未选中的开关轨道）。
- **交互**：`hover`（悬停或获得焦点的控件与列表行）、`selected`（按下的控件，以及当前选中的列表行或选项标签）、`primary`/`on-primary`（高强调操作与已选中的开关）。
- **文本**：`text`（正文、光标，以及高对比度模式下的焦点轮廓）、`text-secondary`（描述、元数据、未选中的导航项）、`text-tertiary`（分组标题、时间戳、占位文本、行号）。
- **线条**：`border`（分隔线与卡片边框）、`outline`（弹出层、菜单、对话框、工具提示、复选框、未选中的开关轨道、选中的选项标签与滚动条）。
- **状态、品牌与叠加层**：`brand`（链接、运行与分支指示）、`completion`（回复结束标记）、`success`、`warning`、`danger`、`scrim`（模态遮罩）、`shadow`（层级阴影）。

**对比度标准**：在明暗两套主题下，[`check-contrast.ts`](../scripts/design-token/check-contrast.ts) 在执行 `just design-gen` 时强制校验以下各项，[`read-theme.ts`](../scripts/design-token/read-theme.ts) 则拒绝任何未被引用的色板条目：

- `text`、`text-secondary`、`primary`、`brand`、`danger`、`success` 与 `warning` 在全部七个表面（`canvas`、`surface-low`、`surface`、`surface-high`、`fill`、`hover`、`selected`）上达到至少 **4.5:1**。
- `text-tertiary` 在五个静态表面（`canvas` 至 `fill`）上达到至少 **4.5:1**，在 `hover` 与 `selected` 上达到至少 **3.8:1**。
- `on-primary` 在 `primary` 上达到至少 **4.5:1**。
- `outline` 与 `surface` 的对比度高于 `border` 与 `surface` 的对比度。
- 深色主题的表面亮度按 `canvas`、`surface-low`、`surface`、`surface-high`、`fill`、`hover`、`selected` 的顺序递增。

`completion` 用于非文本标记，没有对比度要求。

## 组件角色

控件在静息状态下没有边框，在 `canvas` 或 `surface` 容器上按三级填充变化：静息时为 `fill`，悬停或获得焦点时为 `hover`，按下时为 `selected`。网页端、桌面与 Android 的共享组件绑定以下角色：

| 组件                               | 容器或静息角色                         | 状态角色                                                   |
| ---------------------------------- | -------------------------------------- | ---------------------------------------------------------- |
| 对话框、面板、抽屉                 | `scrim` 之上的 `surface`               | 无                                                         |
| 弹出层、菜单、工具提示、提示消息   | `surface-high`，带 `outline` 边框      | 高亮项为 `hover`                                           |
| 保存状态胶囊                       | `surface-high`，带 `outline` 边框      | 保存成功时文字为 `success`；保存失败时文字为 `danger`      |
| 输入框面板                         | `surface`，带 `border` 边框与 `shadow` | 无                                                         |
| 文本输入框、选择触发器、次要按钮   | `fill`                                 | `hover`，按下时为 `selected`；校验失败时显示 `danger` 边框 |
| 主要按钮                           | `primary`，文字为 `on-primary`         | 禁用时为 `fill`，文字为 `text-tertiary`                    |
| 复选框、开关                       | `fill`，带 `outline` 边框              | 选中时为 `primary`，标记为 `on-primary`                    |
| 列表行                             | 透明                                   | `hover`，当前行为 `selected`                               |

输入框面板保留边框，因为浅色主题的 `surface` 与 `canvas` 相同。高对比度模式会为获得焦点的控件添加 `text` 轮廓。

## 生成产物

`just design-gen` 先校验 `tokens.json` 再写出三个 Git 忽略的文件（各端构建/检查/测试脚本会自动触发；`web/vite.config.ts` 也直接读取 `tokens.json` 用于首屏着色）：

| 文件                                                            | 消费方                                                                                                          |
| --------------------------------------------------------------- | --------------------------------------------------------------------------------------------------------------- |
| `web/src/ui/styles/tokens.gen.css`                              | 由 `web/src/ui/styles/tokens.css` 导入（Tailwind `@theme` 的 `rem` 圆角/字体变量、动效变量及明暗/预览色值变量） |
| `desktop/src/gen/theme-colors.ts`                               | 由 `desktop/src/main-window.ts` 读取（各主题的 `canvas`、`surfaceLow`、`text`）                                 |
| `android-native/build/generated/source/tokens/…/LemmaTokens.kt` | 通过 `LemmaTheme` 提供（`LemmaColorScheme`、`sp` 单位 `LemmaTypography`、`dp` 单位 `LemmaShapes`）              |

## 品牌资源

[`gen-brand.ts`](../scripts/brand/gen-brand.ts)（`just brand-gen`，由 `just brand-check` 校验一致性）读取 [`brand-geometry.ts`](../scripts/brand/brand-geometry.ts) 中的固定插画色，生成入库的矢量母版（`logo-mark.svg`、`logo-mark-mono.svg`、`hero-banner.svg`）、GitHub 位图资源（`avatar.png`、`social-preview.png`）以及各端派生图标（`web/public/favicon.svg`、`desktop/icons/icon.{png,ico,icns}`，以及 `android-native/src/main/res/drawable/` 下的 Android 自适应矢量）。
