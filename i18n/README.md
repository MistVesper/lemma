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
| `plural`    | Optional    | Name of a `number` parameter in `params` selecting the plural form.      |

Every placeholder must name a declared parameter, and every declared parameter must appear in the sole form or plural `other` form. English plurals require `one` and `other`; Chinese plurals require `other`.

## Literal braces

Escape literal braces with a backslash (`\{`, `\}`) inside single-quoted YAML so backslashes reach the generator unchanged:

```yaml
provider:
    apiPathDescGoogleGenerativeAi:
        platforms: [web]
        en: 'The path may contain \{model\}.'
        zh: '路径可以包含 \{model\}。'
```

## Failure keys

`i18n/messages/failure.yaml` holds the localized text of failures in four groups, with every key in lowerCamel:

- `failure.reason.<reason>` for every `FailureReason` variant in [`failure.rs`](../crates/lemma-core/src/failure.rs) except `InvalidFields`, whose text comes from its field violations.
- `failure.client.<cause>` for the two causes only clients detect: `engineDisconnected` and `requestTimeout`.
- `failure.field.<field>` for every `Field` variant and `failure.rule.<rule>` for every `FieldRule` variant in [`field_violation.rs`](../crates/lemma-core/src/field_violation.rs) (`OutOfRange` gives `failure.rule.outOfRange`).

Every entry covers both platforms, and every `failure.rule.*` entry declares exactly the `field` string parameter, which carries the text of `failure.field.<field>`. [`failure_copy.rs`](../crates/lemma-core/tests/failure_copy.rs) checks these rules and fails when a key is missing or extra; run `cargo nextest run -p lemma-core` after editing the file.

## Adding a string

1. Add the entry with both `en` and `zh` under its namespace file and nested key, declaring any `params`, `platforms`, or `plural` forms.
2. Run `just scripts-test` and the affected client tests (`just web-test`, `just android-test`); client builds regenerate outputs automatically, or run `just i18n-gen` directly to validate and refresh them without building.

## Outputs

Web build/test scripts and the Android Gradle build run [`gen-i18n.ts`](../scripts/i18n/gen-i18n.ts) automatically (`just i18n-gen` invokes it directly), writing Git-ignored locale files at the paths configured in that script:

- **Web:** i18next JSON locale bundles loaded by [`web/src/i18n/index.ts`](../web/src/i18n/index.ts) (with compile-time key checking in [`web/src/i18n/i18next.d.ts`](../web/src/i18n/i18next.d.ts)).
- **Android:** `strings.xml` string and plural resources compiled by the Android build into `R.string` and `R.plurals` identifiers. Resource names convert each key segment from `camelCase` to `snake_case` joined with underscores (`provider.apiKeyDesc` → `provider_api_key_desc`), and generation fails if two entries map to the same name.
