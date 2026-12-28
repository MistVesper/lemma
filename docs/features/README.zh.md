# 功能目录

[English](README.md) | 中文

[features.yaml](features.yaml) 列出用户可见的功能，以及每项功能在网页端、桌面端与 Android 客户端中的状态。`just features-check` 将其与代码比对，Repo CI 运行该检查。自动生成的[能力矩阵](matrix.zh.md)展示各客户端的状态、未完成的 gap 与旅程数量。本页定义条目格式、更新规则与旅程标签。

## 条目格式

每个键是功能 id，值是一个映射：

```yaml
provider.reset:
  title: Restore a predefined provider
  zh: 重置预置服务商
  uses: [wire.ResetProvider]
  web: yes
  android: { gap: 232 }
```

| 字段 | 必填 | 取值 |
| --- | --- | --- |
| `id`（键） | 是 | `<domain>.<name>`，两部分均为小写 kebab-case |
| `title` | 是 | 用户操作或可见结果，写成简短的英文短语 |
| `zh` | 是 | 同一短语的中文，采用[术语表](../glossary/README.zh.md)中的译法 |
| `uses` | 否 | 该功能依赖的引擎调用与工具，不得重复 |
| `web` | 是 | 在网页端的状态 |
| `android` | 是 | 在 Android 客户端的状态 |
| `desktop` | 否 | 在桌面端的状态，仅在与 `web` 不同时填写；默认取 `web` 的状态 |

id 中的 `<domain>` 决定功能所属的分组。分组共六个，文件按以下顺序排列：

| 分组 | domain |
| --- | --- |
| 轮 | `turn` |
| 会话树 | `tree` |
| 会话 | `session` |
| 服务商与模型 | `provider`、`model` |
| 网页搜索与抓取、执行环境与外观 | `web`、`environment`、`app` |
| 工具 | `tool` |

`uses` 的每一项采用以下三种形式之一：

- `wire.<Variant>`：`lemma-core` 中 `Request` 或 `WatchRequest` 的变体。
- `surface.<Variant>`：`lemma-surface` 中 `SurfaceInput` 表示用户操作的变体。
- `tool.<name>`：`lemma-tool` 中工具的名称。

状态采用以下三种形式之一：

- `yes`：客户端提供该功能。
- `{ gap: <issue> }`：客户端缺少该功能，由该编号的 GitHub issue 跟踪。
- `{ na: <reason> }`：该功能在客户端中没有意义，并注明原因。

## 粒度与更新

- **一个条目对应一项用户能够识别的能力。** 服务于同一能力的请求归入同一条目。条目的各部分在某个客户端中状态不同时，拆分该条目。
- **每个引擎调用都有条目。** 客户端自行发送的每个请求、`SurfaceInput` 的每个用户操作以及每个工具，至少出现在一项功能的 `uses` 中。`lemma-surface` 发送的请求由触发它的 `surface.<Variant>` 覆盖。
- **条目随代码更新。** 在某个客户端中新增、移除或补全功能的提交同时更新其状态。新增 `gap` 之前须先有处于打开状态的 issue。
- **没有 `wire` 或 `surface` 项的条目依靠评审。** 检查在客户端中没有可查找的调用，因此须人工确认其状态。

## 旅程标签

每条[端到端旅程](../testing.zh.md#端到端旅程)用 `@feature:<id>` 标签注明所覆盖的功能：Playwright 写在测试标题中，Android 写在测试函数的 KDoc 中。该 id 必须存在于目录中，且在旅程所操作的客户端中状态必须为 `yes`。

网页端、桌面端与 Android 客户端各自至少需要一条旅程，因此当旅程文件被移动或重命名，导致某个客户端在检查所查找的路径下没有旅程文件时，检查失败。

网页端与桌面端共用 `web/` 中的 React 界面，Android 使用独立的界面。某项功能在其中一个界面有旅程时，只要它在另一个界面的状态为 `yes`，另一个界面也必须有旅程；对于 React 界面，网页端或桌面端任一端的 `yes` 与旅程均计入。

## 命令

- `just features-gen` 根据功能目录、旅程标签与[界面文案](../../i18n/README.zh.md#单平台条目)的 `gap` 字段生成中英文[能力矩阵](matrix.zh.md)。更改其中任何一项后运行该命令。
- `just features-check` 在以下情况失败：条目无效；`uses` 的某一项在代码中不存在；某个调用或工具没有对应功能；状态为 `yes` 而客户端缺少 `uses` 中的某个调用；状态为 `gap` 而客户端已具备 `uses` 中的全部调用；旅程标签缺失或无效；某个客户端没有旅程；两个界面都提供某项功能，而仅有一个界面具备其旅程；能力矩阵未随来源更新。
- `just journeys-atlas` 生成 `tmp/reports/journeys-atlas.html`，按客户端并排展示每项功能已记录的[旅程画面](../testing.zh.md#旅程图集)，并列出没有旅程或存在 `gap` 的功能。
