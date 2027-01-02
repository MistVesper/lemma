# Interface strings

English | [中文](README.zh.md)

`i18n/messages/` holds the English and Chinese UI text of Lemma's clients in platform-neutral YAML sources. [`gen-i18n.ts`](../scripts/i18n/gen-i18n.ts) (`just i18n-gen`) validates those sources and writes the web i18next locales and Android string resources. Edit the YAML sources, never the generated files.

## Source files

Each `messages/<namespace>.yaml` file holds one top-level namespace. Nested maps group messages; a map with `en` or `zh` is a message entry requiring both languages.

```yaml
agent:
    runningTool:
        platforms: [web, android]
        params: { name: string }
        en: "Running {name}…"
        zh: "正在运行 {name}…"
```

| Field       | Requirement | Meaning                                                                  |
| ----------- | ----------- | ------------------------------------------------------------------------ |
| `en`, `zh`  | Required    | English and Chinese text, or plural-form maps when `plural` is present.  |
| `params`    | Optional    | Named parameters (`string` or `number`), referenced in text as `{name}`. |
| `platforms` | Optional    | List of `web` / `android`; omitted includes both.                        |
| `gap`       | Conditional | Number of the open issue that tracks the string's missing platform.      |
| `surface`   | Conditional | The shell or input difference that confines the string to one platform.  |
| `plural`    | Optional    | Name of a `number` parameter in `params` selecting the plural form.      |

Every placeholder must name a declared parameter, and every declared parameter must appear in the sole form or plural `other` form. English plurals require `one` and `other`; Chinese plurals require `other`.

## Single-platform entries

An entry for one platform carries exactly one of `gap` and `surface`; an entry for both platforms carries neither.

- **`gap`** marks a string whose feature the other client still lacks. The issue must be the `gap` of a feature in [features.yaml](../docs/features/features.yaml) or one of the copy-only issues in [`check-gaps.ts`](../scripts/i18n/check-gaps.ts). When the other client starts using the string, list both platforms and delete `gap`.
- **`surface`** marks a string that only one client's shell or input method needs:

| Value | Difference |
| --- | --- |
| `desktop-shell` | Sidebar, side pane, popover, browser, or desktop window of the web and desktop clients |
| `mobile-shell` | Full-screen page, top bar, drawer, or bottom sheet of the Android client |
| `pointer-keyboard` | Text for a control or hint that relies on a pointer or keyboard |
| `touch-gesture` | Text that names a touch gesture |
| `session-grouping` | The session list groups by directory on web and desktop, and by recency on Android |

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

## Literal braces

Escape literal braces with a backslash (`\{`, `\}`) inside single-quoted YAML so backslashes reach the generator unchanged:

```yaml
provider:
    googleApiPathDesc:
        platforms: [web, android]
        en: 'The path may contain \{model\}.'
        zh: '路径可以包含 \{model\}。'
```

## Failure keys

`i18n/messages/failure.yaml` holds the localized text of failures in four groups, with every key in lowerCamel:

- `failure.reason.<reason>` for every `FailureReason` variant in [`failure.rs`](../crates/lemma-core/src/failure.rs) except `InvalidFields`, whose text comes from its field violations.
- `failure.client.<cause>` for the two causes only clients detect: `engineDisconnected` and `requestTimeout`.
- `failure.field.<field>` for every `Field` variant and `failure.rule.<rule>` for every `FieldRule` variant in [`field_violation.rs`](../crates/lemma-core/src/field_violation.rs) (`OutOfRange` gives `failure.rule.outOfRange`).

Every entry covers both platforms, and every `failure.rule.*` entry declares exactly the `field` string parameter, which carries the text of `failure.field.<field>`. [`failure_copy.rs`](../crates/lemma-core/tests/failure_copy.rs) checks these rules and fails when a key is missing or extra; run `cargo nextest run -p lemma-core` after editing the file.

## Model option labels

`modelFeature.option.<value>` names each value of the choice and boolean parameters in lowercase, and `modelFeature.<parameter>.option.<value>` overrides the name where one parameter gives the value another meaning. Clients show the wire value beside the name unless the two differ only in case. [`model_feature_copy.rs`](../crates/lemma-core/tests/model_feature_copy.rs) fails when a value of the parameter catalog has no name or a name has no value.

## Writing UI text

Write the shortest text that leaves no doubt about the action. Terms follow [glossary.yaml](../docs/glossary/glossary.yaml). [`message-style.ts`](../scripts/i18n/message-style.ts) checks periods, placeholders, failure sentences, ellipses, tone, capitalization, punctuation, and spacing on every `just i18n-gen`; add a new product name or acronym to its proper-noun lists.

### Deciding whether the text exists

Ask three questions about every description, subtitle, badge, and status label:

1. Do the label, control state, grouping, options, or placeholder already say this?
2. Does it state a constraint, a side effect, when a change applies, a recovery step, or a template variable?
3. Would a user make a wrong choice or lose data without it?

Delete the text when the first answer is yes, or when the second and third are both no. Keep a status text when color would otherwise be the only cue.

### Roles

| Role | Rule | Example |
| --- | --- | --- |
| Label | Noun phrase of one to three words, always visible | `Base URL` / `接口地址` |
| Placeholder | Example value, fallback value, or the noun of an unlabeled compact row; the chat composer and search fields may name the action | `sk-…` |
| Description | One constraint, side effect, or variable, ending with a period | `Can't be changed after creation.` / `创建后不可修改。` |
| Tooltip | Names an icon-only button or completes truncated text | `Copy code` / `复制代码` |
| Button | Verb, or verb and noun when the verb alone is ambiguous | `Save`, `Add model` |
| Confirmation | Question naming the object, then one sentence naming what is lost | `Delete provider?` `The API key and models will be deleted.` |
| Failure | `<What failed>. <Next step>.`, or one clause without a period when no step helps | `Connection failed. Try again.` / `连接失败，请重试` |
| Empty state | `No <items> yet`, or `No matching <items>` after filtering | `No sessions yet` / `暂无会话` |

### English text

- Use sentence case: capitalize the first word, proper nouns, and acronyms.
- End every independent clause with a period, including where a comma would join two clauses.
- Use contractions, and leave out `please`, `sorry`, and `e.g.`.

### Chinese text

- Join the cause and the next step of a failure with `，` and omit the final period of a single sentence.
- Use `请` at most once, in a failure or recovery text where the next step could read as something Lemma does by itself. Address the user as `你`.
- Write `正在…` for work in progress and `无法…` for an action that failed. Avoid `进行` and passive sentences.
- Translate `reasoning` as `推理` and `thinking` as `思考`.
- Put one space between Chinese characters and Latin letters, digits, or parameters. `failure.rule.*` starts with `{field}` and no space, because clients insert the space when the field name ends in a Latin letter or digit.

### Punctuation and layout

- Descriptions and dialog bodies end with a period. Other single sentences omit it, and text of two or more sentences ends every sentence with one.
- Use `…` for work in progress and for chat and search placeholders, and leave it out of buttons and menus.
- Give short labels room for twice the width of the Chinese text, and let descriptions wrap.
- Keep a sentence in one entry, and join independent items with ` · `.

## Adding a string

1. Add the entry with both `en` and `zh` under its namespace file and nested key, declaring any `params`, `platforms`, or `plural` forms. List a platform only when its client uses the key; [`key-usage.test.ts`](../scripts/i18n/key-usage.test.ts) fails otherwise. Give a [single-platform entry](#single-platform-entries) its `gap` or `surface`.
2. Run `just scripts-test` and the affected client tests (`just web-test`, `just android-test`); client builds regenerate outputs automatically, or run `just i18n-gen` directly to validate and refresh them without building.

## Outputs

Web build/test scripts and the Android Gradle build run [`gen-i18n.ts`](../scripts/i18n/gen-i18n.ts) automatically (`just i18n-gen` invokes it directly), writing Git-ignored locale files at the paths configured in that script:

- **Web:** i18next JSON locale bundles loaded by [`web/src/i18n/index.ts`](../web/src/i18n/index.ts) (with compile-time key checking in [`web/src/i18n/i18next.d.ts`](../web/src/i18n/i18next.d.ts)).
- **Android:** `strings.xml` string and plural resources compiled by the Android build into `R.string` and `R.plurals` identifiers. Resource names convert each key segment from `camelCase` to `snake_case` joined with underscores (`provider.googleApiPathDesc` → `provider_google_api_path_desc`), and generation fails if two entries map to the same name.
