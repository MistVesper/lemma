# 能力矩阵

[English](matrix.md) | 中文

由 `just features-gen` 根据 [features.yaml](features.yaml)、客户端旅程标签与 `i18n/messages/*.yaml` 生成。状态与标签的定义见[功能目录](README.zh.md)。

## 客户端概览

| 客户端 | 已支持 | 未完成 | 不适用 | 旅程已验证 |
| --- | --- | --- | --- | --- |
| 网页端 | 40 | 1 | 1 | 4 / 40 |
| 桌面端 | 41 | 1 | 0 | 2 / 41 |
| Android | 36 | 6 | 0 | 4 / 36 |

## 未完成的跨客户端差异

| Issue | 受影响的客户端 | 受阻的功能 | 单平台文案数 |
| --- | --- | --- | --- |
| [#232](https://github.com/MistVesper/lemma/issues/232) | Android | `turn.params`、`turn.web-search-mode`、`provider.endpoint-paths`、`provider.reset`、`model.features` | 170 |
| [#306](https://github.com/MistVesper/lemma/issues/306) | 网页端、桌面端、Android | `provider.multi-endpoint` | 0 |

## 轮

| 功能 ID | 能力 | 引擎与工具契约 | 网页端 | 桌面端 | Android | 端到端旅程 |
| --- | --- | --- | --- | --- | --- | --- |
| `turn.send` | 发送消息并流式显示回复 | `surface.Submit` | 支持 | 支持 | 支持 | 网页端 1 · 桌面端 1 · Android 1 |
| `turn.follow-up` | 在运行中的轮之后排队发送消息 | `surface.Submit` | 支持 | 支持 | 支持 | — |
| `turn.steer` | 中途调整运行中的轮 | `surface.Steer` | 支持 | 支持 | 支持 | — |
| `turn.stop` | 停止运行中的轮 | `surface.Stop` | 支持 | 支持 | 支持 | 网页端 1 · Android 1 |
| `turn.regenerate` | 重新生成回复 | `surface.Regenerate` | 支持 | 支持 | 支持 | — |
| `turn.inspect` | 查看步骤详情 | `surface.Inspect` | 支持 | 支持 | 支持 | — |
| `turn.usage` | 显示每条回复与整个会话的词元用量 | — | 支持 | 支持 | 支持 | — |
| `turn.duration` | 显示回复耗时 | — | 支持 | 支持 | 支持 | — |
| `turn.params` | 按轮设置请求参数 | — | 支持 | 支持 | 未完成 [#232](https://github.com/MistVesper/lemma/issues/232) | — |
| `turn.web-search-mode` | 选择每一轮的网页搜索方式 | — | 支持 | 支持 | 未完成 [#232](https://github.com/MistVesper/lemma/issues/232) | — |

## 会话树

| 功能 ID | 能力 | 引擎与工具契约 | 网页端 | 桌面端 | Android | 端到端旅程 |
| --- | --- | --- | --- | --- | --- | --- |
| `tree.browse` | 浏览并切换分支 | `surface.SelectLeaf` | 支持 | 支持 | 支持 | — |
| `tree.rewind` | 替换先前的提问 | `surface.Rewind`、`surface.CancelRewind` | 支持 | 支持 | 支持 | — |
| `tree.label` | 为分支添加标签 | `surface.SetLabel` | 支持 | 支持 | 支持 | — |

## 会话

| 功能 ID | 能力 | 引擎与工具契约 | 网页端 | 桌面端 | Android | 端到端旅程 |
| --- | --- | --- | --- | --- | --- | --- |
| `session.list` | 实时显示会话列表 | `wire.WatchSessions`、`wire.WatchSession` | 支持 | 支持 | 支持 | 网页端 1 · Android 1 |
| `session.create` | 新建会话 | `wire.CreateSession` | 支持 | 支持 | 支持 | — |
| `session.rename` | 重命名会话 | `wire.RenameSession` | 支持 | 支持 | 支持 | — |
| `session.delete` | 删除会话 | `wire.DeleteSession` | 支持 | 支持 | 支持 | — |
| `session.draft` | 按会话保存未发送的文本 | `wire.GetDraft`、`wire.SetDraft` | 支持 | 支持 | 支持 | 网页端 1 · 桌面端 1 · Android 1 |
| `session.control` | 从其他客户端接管会话 | `surface.TakeControl` | 支持 | 支持 | 支持 | — |
| `session.directories` | 为会话绑定宿主机目录 | `wire.SetSessionDirectories`、`wire.ListDirectories` | 支持 | 支持 | 支持 | — |
| `session.workspaces` | 新建与删除命名工作区 | `wire.ListWorkspaces`、`wire.CreateWorkspace`、`wire.DeleteWorkspace` | 支持 | 支持 | 支持 | — |

## 服务商与模型

| 功能 ID | 能力 | 引擎与工具契约 | 网页端 | 桌面端 | Android | 端到端旅程 |
| --- | --- | --- | --- | --- | --- | --- |
| `provider.list` | 列出模型服务商 | `wire.ListProviders` | 支持 | 支持 | 支持 | — |
| `provider.custom` | 添加与删除自定义服务商 | `wire.CreateProvider`、`wire.DeleteProvider` | 支持 | 支持 | 支持 | — |
| `provider.endpoint-paths` | 自定义请求路径 | — | 支持 | 支持 | 未完成 [#232](https://github.com/MistVesper/lemma/issues/232) | — |
| `provider.key` | 保存预置服务商的密钥并启用 | `wire.UpdateProvider`、`wire.UpdateProviderEndpoint` | 支持 | 支持 | 支持 | — |
| `provider.multi-endpoint` | 在自定义服务商上增删 API 格式端点 | `wire.AddProviderEndpoint`、`wire.RemoveProviderEndpoint` | 未完成 [#306](https://github.com/MistVesper/lemma/issues/306) | 未完成 [#306](https://github.com/MistVesper/lemma/issues/306) | 未完成 [#306](https://github.com/MistVesper/lemma/issues/306) | — |
| `provider.reset` | 重置预置服务商 | `wire.ResetProvider` | 支持 | 支持 | 未完成 [#232](https://github.com/MistVesper/lemma/issues/232) | — |
| `provider.check` | 测试模型连通性 | `wire.CheckProvider` | 支持 | 支持 | 支持 | — |
| `model.fetch` | 添加服务商提供的模型 | `wire.FetchModels`、`wire.NewModels` | 支持 | 支持 | 支持 | — |
| `model.features` | 编辑模型特性与参数 | — | 支持 | 支持 | 未完成 [#232](https://github.com/MistVesper/lemma/issues/232) | — |
| `model.remove-confirm` | 移除模型前二次确认 | — | 支持 | 支持 | 支持 | — |

## 网页搜索与抓取、执行环境与外观

| 功能 ID | 能力 | 引擎与工具契约 | 网页端 | 桌面端 | Android | 端到端旅程 |
| --- | --- | --- | --- | --- | --- | --- |
| `web.providers` | 配置网页搜索与抓取服务商及其顺序 | `wire.ListWebProviders`、`wire.UpdateWebProvider`、`wire.SetWebProviderOrder` | 支持 | 支持 | 支持 | — |
| `web.backend-capabilities` | 展示网页后端能力范围与启用状态 | — | 支持 | 支持 | 支持 | — |
| `environment.settings` | 设置终端、PATH 与环境变量 | `wire.GetEnvironment`、`wire.UpdateEnvironment` | 支持 | 支持 | 支持 | — |
| `app.appearance` | 选择主题与语言 | — | 支持 | 支持 | 支持 | — |
| `app.system-language` | 界面语言跟随系统 | — | 支持 | 支持 | 支持 | — |
| `app.engine-failure` | 说明引擎启动失败的原因 | — | 不适用 | 支持 | 支持 | — |

## 工具

| 功能 ID | 能力 | 引擎与工具契约 | 网页端 | 桌面端 | Android | 端到端旅程 |
| --- | --- | --- | --- | --- | --- | --- |
| `tool.read-file` | 读取文件 | `tool.read_file` | 支持 | 支持 | 支持 | — |
| `tool.write-file` | 写入文件 | `tool.write_file` | 支持 | 支持 | 支持 | — |
| `tool.shell` | 执行命令 | `tool.shell` | 支持 | 支持 | 支持 | — |
| `tool.web-search` | 搜索网页 | `tool.web_search` | 支持 | 支持 | 支持 | — |
| `tool.web-fetch` | 抓取网页 | `tool.web_fetch` | 支持 | 支持 | 支持 | — |
