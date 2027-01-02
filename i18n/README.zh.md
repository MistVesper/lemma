# 界面文案

[English](README.md) | 中文

`i18n/messages/` 以平台无关的 YAML 源文件存放 Lemma 客户端的中英文界面文案。[`gen-i18n.ts`](../scripts/i18n/gen-i18n.ts)（`just i18n-gen`）校验源文件并生成网页端的 i18next 语言包与 Android 字符串资源。只编辑 YAML 源文件，不要手改生成文件。

## 源文件

每个 `messages/<namespace>.yaml` 对应一个顶层命名空间。嵌套映射用于分组，包含 `en` 或 `zh` 的映射为一条文案条目，且两种语言必填。

```yaml
agent:
    runningTool:
        platforms: [web, android]
        params: { name: string }
        en: "Running {name}…"
        zh: "正在运行 {name}…"
```

| 字段        | 约束 | 含义                                                       |
| ----------- | ---- | ---------------------------------------------------------- |
| `en`、`zh`  | 必填 | 中英文文案；声明 `plural` 时为复数形态映射。               |
| `params`    | 可选 | 具名参数（`string` 或 `number`），文案中以 `{name}` 引用。 |
| `platforms` | 可选 | 包含 `web` 或 `android` 的列表；省略则同时面向两端。       |
| `gap`       | 条件 | 跟踪所缺平台的 issue 编号，该 issue 处于打开状态。         |
| `surface`   | 条件 | 使该文案仅用于一个平台的外壳或输入方式差异。               |
| `plural`    | 可选 | `params` 中某个 `number` 参数的名称，用于选择复数形态。    |

每个占位符都必须对应已声明的参数，每个已声明的参数都必须出现在唯一文案或复数 `other` 形态中。英文复数必填 `one` 与 `other`；中文复数必填 `other`。

## 单平台条目

面向一个平台的条目必须且只能声明 `gap` 与 `surface` 之一；面向两个平台的条目两者都不声明。

- **`gap`** 标记另一客户端尚缺对应功能的文案。该 issue 必须是 [features.yaml](../docs/features/features.yaml) 中某项功能的 `gap`，或 [`check-gaps.ts`](../scripts/i18n/check-gaps.ts) 中列出的仅涉及文案的 issue。另一客户端开始使用该文案时，列出两个平台并删除 `gap`。
- **`surface`** 标记仅由某一客户端的外壳或输入方式所需的文案：

| 取值 | 差异 |
| --- | --- |
| `desktop-shell` | 网页端与桌面端的侧边栏、侧面板、弹出层、浏览器或桌面窗口 |
| `mobile-shell` | Android 客户端的全屏页面、顶栏、抽屉或底部面板 |
| `pointer-keyboard` | 依赖指针或键盘的控件与提示文案 |
| `touch-gesture` | 写明触摸手势的文案 |
| `session-grouping` | 会话列表在网页端与桌面端按目录分组，在 Android 上按时间分组 |

```yaml
session:
    webSearchOff:
        platforms: [web]
        gap: 232
        en: "Off"
        zh: "关闭"
    showList:
        platforms: [android]
        surface: mobile-shell
        en: "Show sessions"
        zh: "显示会话列表"
```

## 字面花括号

字面花括号使用反斜杠转义（`\{`、`\}`），并用 YAML 单引号包裹以将反斜杠原样传给生成器：

```yaml
provider:
    googleApiPathDesc:
        platforms: [web, android]
        en: 'The path may contain \{model\}.'
        zh: '路径可以包含 \{model\}。'
```

## 失败文案键

`i18n/messages/failure.yaml` 存放失败的本地化文案，分为四组，键名均为 lowerCamel：

- `failure.reason.<reason>`：[`failure.rs`](../crates/lemma-core/src/failure.rs) 中 `FailureReason` 的每个变体对应一个键，`InvalidFields` 除外，其文案由字段违规生成。
- `failure.client.<cause>`：仅由客户端检测到的两种原因，即 `engineDisconnected` 与 `requestTimeout`。
- `failure.field.<field>`：[`field_violation.rs`](../crates/lemma-core/src/field_violation.rs) 中 `Field` 的每个变体对应一个键；`failure.rule.<rule>`：同一文件中 `FieldRule` 的每个变体对应一个键（`OutOfRange` 得到 `failure.rule.outOfRange`）。

每个条目都覆盖两个平台；每个 `failure.rule.*` 条目必须且只能声明 `field` 字符串参数，其值为 `failure.field.<field>` 的文案。[`failure_copy.rs`](../crates/lemma-core/tests/failure_copy.rs) 校验这些规则，并在键缺失或多余时失败；编辑该文件后运行 `cargo nextest run -p lemma-core`。

## 模型选项名称

`modelFeature.option.<value>` 为枚举参数与布尔参数的每个取值提供名称，键为取值的小写形式；某个参数赋予取值其他含义时，用 `modelFeature.<parameter>.option.<value>` 覆盖名称。客户端在名称旁显示 wire 值，两者仅大小写不同时只显示一次。参数目录中的取值缺少名称，或名称没有对应取值时，[`model_feature_copy.rs`](../crates/lemma-core/tests/model_feature_copy.rs) 失败。

## 编写界面文案

用最短的文字说清操作。术语以 [glossary.yaml](../docs/glossary/glossary.yaml) 为准。每次运行 `just i18n-gen` 时，[`message-style.ts`](../scripts/i18n/message-style.ts) 都会检查句号、占位符、失败文案的分句、省略号、语气、大小写、标点与空格；新的产品名或缩写需加入其中的专有名词列表。

### 判断文案是否需要存在

对每条说明、副标题、徽标和状态文字问三个问题：

1. 标签、控件状态、分组、选项或占位符是否已经说明了它？
2. 它是否写明约束、副作用、生效时机、恢复方法或模板变量？
3. 去掉它之后，用户是否会选错或丢失数据？

第一问为“是”，或第二、三问都为“否”时，删除该文案。状态只能靠颜色辨认时，保留状态文字。

### 各类文案

| 类型 | 规则 | 示例 |
| --- | --- | --- |
| 标签 | 一到三个词的名词短语，始终可见 | `Base URL` / `接口地址` |
| 占位符 | 示例值、回退值，或无标签紧凑行的字段名；聊天输入框与搜索框可以写动作 | `sk-…` |
| 说明 | 一条约束、副作用或变量，以句号结尾 | `Can't be changed after creation.` / `创建后不可修改。` |
| 工具提示 | 为仅图标的按钮命名，或补全被截断的文字 | `Copy code` / `复制代码` |
| 按钮 | 单个动词；有歧义时用动词加名词 | `Save`、`Add model` |
| 确认对话框 | 标题用问句写明对象，正文用一句话写明损失 | `Delete provider?` `The API key and models will be deleted.` |
| 失败 | `<What failed>. <Next step>.`；没有可行步骤时写单句且不加句号 | `Connection failed. Try again.` / `连接失败，请重试` |
| 空状态 | `No <items> yet`；筛选无结果时用 `No matching <items>` | `No sessions yet` / `暂无会话` |

### 英文文案

- 使用句首大写：大写首词、专有名词与缩写。
- 每个独立分句都以句号结尾，包括可以用逗号连接两个分句的位置。
- 使用缩写形式，省略 `please`、`sorry` 与 `e.g.`。

### 中文文案

- 失败原因与下一步用 `，` 连接，单句末尾省略句号。
- `请` 最多出现一次，用于下一步可能被误读为 Lemma 自动执行的失败或恢复文案。称呼用户用 `你`。
- 进行中写 `正在…`，操作失败写 `无法…`。避免 `进行` 与被动句。
- `reasoning` 译为 `推理`，`thinking` 译为 `思考`。
- 汉字与拉丁字母、数字、参数之间留一个空格。`failure.rule.*` 以 `{field}` 开头且不留空格，因为客户端会在字段名以拉丁字母或数字结尾时补空格。

### 标点与布局

- 说明与对话框正文以句号结尾；其他单句省略句号；两句及以上时每句都加。
- `…` 用于进行中状态，以及聊天与搜索占位符；按钮和菜单省略它。
- 短标签按中文宽度的两倍预留空间，说明文字允许换行。
- 一句话放在一个条目中，相互独立的项目用 ` · ` 连接。

## 新增文案

1. 在对应命名空间文件与嵌套键下添加包含 `en` 与 `zh` 的条目，按需声明 `params`、`platforms` 或 `plural`。只列出客户端实际使用该键的平台，否则 [`key-usage.test.ts`](../scripts/i18n/key-usage.test.ts) 会失败。为[单平台条目](#单平台条目)声明 `gap` 或 `surface`。
2. 运行 `just scripts-test` 及受影响的客户端测试（`just web-test`、`just android-test`）；客户端构建会自动重新生成产物，也可以直接运行 `just i18n-gen` 做校验与刷新。

## 生成产物

Web 构建/测试脚本与 Android Gradle 构建会自动运行 [`gen-i18n.ts`](../scripts/i18n/gen-i18n.ts)（也可直接运行 `just i18n-gen`），按脚本配置的路径写出 Git 忽略的语言文件：

- **Web**：i18next JSON 语言包，由 [`web/src/i18n/index.ts`](../web/src/i18n/index.ts) 加载，并通过 [`web/src/i18n/i18next.d.ts`](../web/src/i18n/i18next.d.ts) 提供编译期键名校验。
- **Android**：`strings.xml` 字符串与复数资源，由 Android 构建编译为 `R.string` 与 `R.plurals` 标识符。资源名将键路径各段从 `camelCase` 转为 `snake_case` 并以下划线连接（`provider.googleApiPathDesc` → `provider_google_api_path_desc`），若两条文案映射到同一资源名则生成失败。
