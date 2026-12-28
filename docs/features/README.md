# Feature catalog

English | [中文](README.zh.md)

[features.yaml](features.yaml) lists the features a user can see and the status of each one in the web, desktop, and Android clients. `just features-check` compares it with the code, and Repo CI runs that check. The generated [capability matrix](matrix.md) shows the statuses, open gaps, and journey counts of all clients. This page defines the entry format, the update rules, and the journey tags.

## Entry format

Each key is a feature id, and its value is a mapping:

```yaml
provider.reset:
  title: Restore a predefined provider
  zh: 重置预置服务商
  uses: [wire.ResetProvider]
  web: yes
  android: { gap: 232 }
```

| Field | Required | Value |
| --- | --- | --- |
| `id` (the key) | Yes | `<domain>.<name>`, each part in lowercase kebab-case |
| `title` | Yes | The user action or visible result, as a short English phrase |
| `zh` | Yes | The same phrase in Chinese, with the terms of the [glossary](../glossary/README.md) |
| `uses` | No | The engine calls and tools the feature depends on, without duplicates |
| `web` | Yes | The status in the web client |
| `android` | Yes | The status in the Android client |
| `desktop` | No | The status in the desktop client, given only when it differs from `web`; the default is the `web` status |

The `<domain>` of the id places the feature in one of six groups, and the file lists the groups in this order:

| Group | Domains |
| --- | --- |
| Turns | `turn` |
| Conversation tree | `tree` |
| Sessions | `session` |
| Providers & models | `provider`, `model` |
| Web, environment & appearance | `web`, `environment`, `app` |
| Tools | `tool` |

A `uses` item has one of three forms:

- `wire.<Variant>`: a variant of `Request` or `WatchRequest` in `lemma-core`.
- `surface.<Variant>`: a variant of `SurfaceInput` in `lemma-surface` that carries a user action.
- `tool.<name>`: the name of a tool in `lemma-tool`.

A status has one of three forms:

- `yes`: the client offers the feature.
- `{ gap: <issue> }`: the client lacks the feature, and the GitHub issue with this number tracks it.
- `{ na: <reason> }`: the feature has no meaning in the client, for the stated reason.

## Granularity and updates

- **One entry is one capability a user recognizes.** Requests that serve the same capability share an entry. Split an entry when its parts have different statuses in a client.
- **Every engine call has an entry.** Each request a client sends itself, each user action of `SurfaceInput`, and each tool appears in the `uses` of at least one feature. Requests that `lemma-surface` sends are covered by the `surface.<Variant>` that causes them.
- **The entry changes with the code.** The commit that adds, removes, or completes a feature in a client updates its status. A new `gap` needs an open issue first.
- **An entry without `wire` or `surface` items relies on review.** The check has no call to look for in the client, so confirm its statuses by hand.

## Journey tags

Each [end-to-end journey](../testing.md#end-to-end-journeys) names the features it covers with `@feature:<id>` tags: in the test title for Playwright, and in the KDoc of the test function for Android. The id must be in the catalog, and the status in the client the journey drives must be `yes`.

The web, desktop, and Android clients each need at least one journey, so the check fails when a moved or renamed journey file leaves a client without a file at the paths it searches.

Web and desktop share the React interface in `web/`, and Android has its own. A feature with a journey in one of these two interfaces needs one in the other as soon as its status there is `yes`; for the React interface, a `yes` and a journey in either web or desktop count.

## Commands

- `just features-gen` writes the English and Chinese [capability matrix](matrix.md) from the catalog, the journey tags, and the `gap` fields of the [interface strings](../../i18n/README.md#single-platform-entries). Run it after changing any of them.
- `just features-check` fails on an invalid entry, on a `uses` item missing from the code, on a call or tool without a feature, on a `yes` whose client lacks a call in `uses`, on a `gap` whose client already makes every call in `uses`, on a missing or invalid journey tag, on a client without journeys, on a feature with a journey in only one of the two interfaces that offer it, and on an out-of-date capability matrix.
- `just journeys-atlas` writes `tmp/reports/journeys-atlas.html`, which places the recorded [journey frames](../testing.md#journey-atlas) of each feature side by side per client and lists the features without a journey or with a `gap`.
