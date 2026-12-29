# Capability matrix

English | [中文](matrix.zh.md)

Generated from [features.yaml](features.yaml), the client journey tags, and `i18n/messages/*.yaml` by `just features-gen`. The [feature catalog](README.md) defines the statuses and tags.

## Client overview

| Client | Supported | Open gaps | N/A | Journey-verified |
| --- | --- | --- | --- | --- |
| Web | 40 | 1 | 1 | 4 / 40 |
| Desktop | 41 | 1 | 0 | 2 / 41 |
| Android | 36 | 6 | 0 | 4 / 36 |

## Open cross-client gaps

| Issue | Affected clients | Blocked features | Single-platform strings |
| --- | --- | --- | --- |
| [#232](https://github.com/MistVesper/lemma/issues/232) | Android | `turn.params`, `turn.web-search-mode`, `provider.endpoint-paths`, `provider.reset`, `model.features` | 170 |
| [#306](https://github.com/MistVesper/lemma/issues/306) | Web, Desktop, Android | `provider.multi-endpoint` | 0 |

## Turns

| Feature ID | Capability | Engine / tool contract | Web | Desktop | Android | E2E journeys |
| --- | --- | --- | --- | --- | --- | --- |
| `turn.send` | Send a message and stream the reply | `surface.Submit` | Yes | Yes | Yes | Web 1 · Desktop 1 · Android 1 |
| `turn.follow-up` | Queue a message behind the running turn | `surface.Submit` | Yes | Yes | Yes | — |
| `turn.steer` | Redirect the running turn | `surface.Steer` | Yes | Yes | Yes | — |
| `turn.stop` | Stop the running turn | `surface.Stop` | Yes | Yes | Yes | Web 1 · Android 1 |
| `turn.regenerate` | Ask a question again | `surface.Regenerate` | Yes | Yes | Yes | — |
| `turn.inspect` | Open the details of a step | `surface.Inspect` | Yes | Yes | Yes | — |
| `turn.usage` | Show token usage per reply and session | — | Yes | Yes | Yes | — |
| `turn.duration` | Show how long a reply took | — | Yes | Yes | Yes | — |
| `turn.params` | Set request parameters per turn | — | Yes | Yes | Gap [#232](https://github.com/MistVesper/lemma/issues/232) | — |
| `turn.web-search-mode` | Choose the web search of a turn | — | Yes | Yes | Gap [#232](https://github.com/MistVesper/lemma/issues/232) | — |

## Conversation tree

| Feature ID | Capability | Engine / tool contract | Web | Desktop | Android | E2E journeys |
| --- | --- | --- | --- | --- | --- | --- |
| `tree.browse` | Browse and switch branches | `surface.SelectLeaf` | Yes | Yes | Yes | — |
| `tree.rewind` | Replace an earlier question | `surface.Rewind`, `surface.CancelRewind` | Yes | Yes | Yes | — |
| `tree.label` | Label a branch | `surface.SetLabel` | Yes | Yes | Yes | — |

## Sessions

| Feature ID | Capability | Engine / tool contract | Web | Desktop | Android | E2E journeys |
| --- | --- | --- | --- | --- | --- | --- |
| `session.list` | List sessions live | `wire.WatchSessions`, `wire.WatchSession` | Yes | Yes | Yes | Web 1 · Android 1 |
| `session.create` | Create a session | `wire.CreateSession` | Yes | Yes | Yes | — |
| `session.rename` | Rename a session | `wire.RenameSession` | Yes | Yes | Yes | — |
| `session.delete` | Delete a session | `wire.DeleteSession` | Yes | Yes | Yes | — |
| `session.draft` | Keep unsent text per session | `wire.GetDraft`, `wire.SetDraft` | Yes | Yes | Yes | Web 1 · Desktop 1 · Android 1 |
| `session.control` | Take over a session from another client | `surface.TakeControl` | Yes | Yes | Yes | — |
| `session.directories` | Bind host directories to a session | `wire.SetSessionDirectories`, `wire.ListDirectories` | Yes | Yes | Yes | — |
| `session.workspaces` | Create and delete named workspaces | `wire.ListWorkspaces`, `wire.CreateWorkspace`, `wire.DeleteWorkspace` | Yes | Yes | Yes | — |

## Providers & models

| Feature ID | Capability | Engine / tool contract | Web | Desktop | Android | E2E journeys |
| --- | --- | --- | --- | --- | --- | --- |
| `provider.list` | List model providers | `wire.ListProviders` | Yes | Yes | Yes | — |
| `provider.custom` | Add and delete a custom provider | `wire.CreateProvider`, `wire.DeleteProvider` | Yes | Yes | Yes | — |
| `provider.endpoint-paths` | Override custom request path | — | Yes | Yes | Gap [#232](https://github.com/MistVesper/lemma/issues/232) | — |
| `provider.key` | Save the key and enable a predefined provider | `wire.UpdateProvider`, `wire.UpdateProviderEndpoint` | Yes | Yes | Yes | — |
| `provider.multi-endpoint` | Add and remove API format endpoints on custom providers | `wire.AddProviderEndpoint`, `wire.RemoveProviderEndpoint` | Gap [#306](https://github.com/MistVesper/lemma/issues/306) | Gap [#306](https://github.com/MistVesper/lemma/issues/306) | Gap [#306](https://github.com/MistVesper/lemma/issues/306) | — |
| `provider.reset` | Restore a predefined provider | `wire.ResetProvider` | Yes | Yes | Gap [#232](https://github.com/MistVesper/lemma/issues/232) | — |
| `provider.check` | Test the connection of a model | `wire.CheckProvider` | Yes | Yes | Yes | — |
| `model.fetch` | Add models a provider reports | `wire.FetchModels`, `wire.NewModels` | Yes | Yes | Yes | — |
| `model.features` | Edit model capabilities and parameters | — | Yes | Yes | Gap [#232](https://github.com/MistVesper/lemma/issues/232) | — |
| `model.remove-confirm` | Confirm before removing a model | — | Yes | Yes | Yes | — |

## Web, environment & appearance

| Feature ID | Capability | Engine / tool contract | Web | Desktop | Android | E2E journeys |
| --- | --- | --- | --- | --- | --- | --- |
| `web.providers` | Configure and order web providers | `wire.ListWebProviders`, `wire.UpdateWebProvider`, `wire.SetWebProviderOrder` | Yes | Yes | Yes | — |
| `web.backend-capabilities` | Show web backend capabilities and active status | — | Yes | Yes | Yes | — |
| `environment.settings` | Choose the shell, PATH, and variables | `wire.GetEnvironment`, `wire.UpdateEnvironment` | Yes | Yes | Yes | — |
| `app.appearance` | Choose theme and language | — | Yes | Yes | Yes | — |
| `app.system-language` | Follow the system interface language | — | Yes | Yes | Yes | — |
| `app.engine-failure` | Explain an engine that failed to start | — | N/A | Yes | Yes | — |

## Tools

| Feature ID | Capability | Engine / tool contract | Web | Desktop | Android | E2E journeys |
| --- | --- | --- | --- | --- | --- | --- |
| `tool.read-file` | Read a file | `tool.read_file` | Yes | Yes | Yes | — |
| `tool.write-file` | Write a file | `tool.write_file` | Yes | Yes | Yes | — |
| `tool.shell` | Run a command | `tool.shell` | Yes | Yes | Yes | — |
| `tool.web-search` | Search the web | `tool.web_search` | Yes | Yes | Yes | — |
| `tool.web-fetch` | Fetch a page | `tool.web_fetch` | Yes | Yes | Yes | — |
