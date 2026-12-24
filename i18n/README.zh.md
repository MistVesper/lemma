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
| `plural`    | 可选 | `params` 中某个 `number` 参数的名称，用于选择复数形态。    |

每个占位符都必须对应已声明的参数，每个已声明的参数都必须出现在唯一文案或复数 `other` 形态中。英文复数必填 `one` 与 `other`；中文复数必填 `other`。

## 字面花括号

字面花括号使用反斜杠转义（`\{`、`\}`），并用 YAML 单引号包裹以将反斜杠原样传给生成器：

```yaml
provider:
    apiPathDescGoogleGenerativeAi:
        platforms: [web]
        en: 'The path may contain \{model\}.'
        zh: '路径可以包含 \{model\}。'
```

## 失败文案键

`i18n/messages/failure.yaml` 存放失败的本地化文案，分为四组，键名均为 lowerCamel：

- `failure.reason.<reason>`：[`failure.rs`](../crates/lemma-core/src/failure.rs) 中 `FailureReason` 的每个变体对应一个键，`InvalidFields` 除外，其文案由字段违规生成。
- `failure.client.<cause>`：仅由客户端检测到的两种原因，即 `engineDisconnected` 与 `requestTimeout`。
- `failure.field.<field>`：[`field_violation.rs`](../crates/lemma-core/src/field_violation.rs) 中 `Field` 的每个变体对应一个键；`failure.rule.<rule>`：同一文件中 `FieldRule` 的每个变体对应一个键（`OutOfRange` 得到 `failure.rule.outOfRange`）。

每个条目都覆盖两个平台；每个 `failure.rule.*` 条目必须且只能声明 `field` 字符串参数，其值为 `failure.field.<field>` 的文案。[`failure_copy.rs`](../crates/lemma-core/tests/failure_copy.rs) 校验这些规则，并在键缺失或多余时失败；编辑该文件后运行 `cargo nextest run -p lemma-core`。

## 新增文案

1. 在对应命名空间文件与嵌套键下添加包含 `en` 与 `zh` 的条目，按需声明 `params`、`platforms` 或 `plural`。
2. 运行 `just scripts-test` 及受影响的客户端测试（`just web-test`、`just mobile-android-test`）；客户端构建会自动重新生成产物，也可以直接运行 `just i18n-gen` 做校验与刷新。

## 生成产物

Web 构建/测试脚本与 Android Gradle 构建会自动运行 [`gen-i18n.ts`](../scripts/i18n/gen-i18n.ts)（也可直接运行 `just i18n-gen`），按脚本配置的路径写出 Git 忽略的语言文件：

- **Web**：i18next JSON 语言包，由 [`web/src/i18n/index.ts`](../web/src/i18n/index.ts) 加载，并通过 [`web/src/i18n/i18next.d.ts`](../web/src/i18n/i18next.d.ts) 提供编译期键名校验。
- **Android**：`strings.xml` 字符串与复数资源，由 Compose 编译为 `Res.string` 与 `Res.plurals` 访问器。资源名将键路径各段从 `camelCase` 转为 `snake_case` 并以下划线连接（`provider.apiKeyDesc` → `provider_api_key_desc`），若两条文案映射到同一资源名则生成失败。
