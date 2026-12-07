# 双语文档

[English](README.md) | 中文

Lemma 的文档以英文与简体中文两种语言维护。本页定义配对契约、它的检查及适用范围，以及 GitHub issue 与 PR 的翻译；[glossary.yaml](../glossary/glossary.yaml)（渲染为 [docs/glossary/README.zh.md](../glossary/README.zh.md#术语译法)）是术语的权威来源。

## 配对契约

- **两种语言具有同等效力。** 文档可以先用任一语言写成，再据此翻译出对应版本。两个文件表述相同的内容。
- **一对文件是三个同级文件。** 英文 `foo.md`、中文 `foo.zh.md` 与一致性记录 `foo.i18n.yaml` 位于同一目录。修改其中一侧的提交同时更新另一侧与记录。
- **一致性记录。** `foo.i18n.yaml` 为每个标题小节保存一个条目。键是该小节英文标题的 slug 路径（第一个标题之前的文字为 `/`；重复的路径加 `~2`、`~3`……），条目保存该小节英文文本与中文文本各自的哈希，代码块计算在内：

  ```yaml
  /bilingual-documentation/the-pairing-contract:
    en: 0b5c1e0e3f1a2d47
    zh: 9a4e8c2f71d03b65
  ```

  一侧的第 `i` 个小节对应另一侧的第 `i` 个小节。修改不同的小节改动的是记录中不同的行，因此只有两个分支修改了同一小节时，合并才会在记录上冲突；先解决 Markdown 的冲突，再重新记录这对文件。记录一对文件，即声明两侧在当前内容下表述相同。
- **语言切换行。** H1 的下一行在英文文件中为 `English | [中文](foo.zh.md)`，在中文文件中为 `[English](foo.md) | 中文`。
- **结构与对应文件一致。** 标题层级与顺序、列表类型与条目数、表格行列数以及链接目标一一对应。代码块逐行对应，只有注释可以翻译。中文文件中指向已配对文档的链接指向其 `.zh.md` 一侧。

## 检查

`just docs-pairing-check` 检查每一对文件：

1. 范围内的每份文档都有对应文件与记录。
2. 两侧的标题层级与顺序相同。
3. 记录等于由当前内容计算出的记录，因此任一侧改动后未重新记录即失败。
4. 单语例外文档没有 `.zh.md` 也没有 `.i18n.yaml`；生成配对文档没有 `.i18n.yaml`。

`just docs-pairing-check <file>...` 只检查指定的配对；一对文件中的任一文件都可以指代这一对。Spec CI 运行完整检查。

检查只比较哈希与标题结构。已记录的一对文件仍可能在含义、术语、列表、表格或链接上不一致；记录之前先确认这些内容。

## 更新一对文件

1. 运行 `just docs-brief`，或用 `just docs-brief <file>...` 指定配对。它为每对不同步的文件打印一份翻译简报。若只有一侧修改了部分小节，简报包含每个改动小节最近一次与记录相符的已提交原文、当前原文、带行号的当前对应文本，以及改动涉及的[术语](../glossary/README.zh.md#术语译法)行。新配对、未记录的配对、两侧都有改动，或增删了小节时，简报改为整篇文档的任务。
2. 修改对应文件。只改原文改动涉及的内容，其余部分保留已审阅的措辞。
3. 用 `just docs-pairing <file>` 记录这对文件，再用 `just docs-pairing-check <file>` 检查。`just docs-pairing --all` 一次记录全部配对。

## 范围与例外

**范围**：面向人类读者的 Markdown 文档——`README.md`（`.agents/skills/` 除外）与 `docs/`。

**例外**（不使用 `.i18n.yaml` 记录）：

- 全部 `AGENTS.md` 文件（根目录与子目录），它们是纯英文的智能体指令。
- `.agents/skills/` 下的全部文件（`README.md`、`SKILL.md` 及 `references/`），工具与智能体按英文原样读取。
- 生成文件，包括 `docs/glossary/README.md` 与 [docs/glossary/README.zh.md](../glossary/README.zh.md)（由 [glossary.yaml](../glossary/glossary.yaml) 生成，经 `just glossary-check` 校验）。

## GitHub issue 与 PR

[Translation 工作流](../../.github/workflows/translation.yml)将 issue、PR 的标题与正文以及每条评论维护为英中双语（围栏代码块、行内代码与 URL 原样保留，并遵循 [docs/glossary/README.zh.md](../glossary/README.zh.md#术语译法) 中的术语译法）：

- **读写规则**：可以用中文、英文或其他语言撰写；工作流会将主标题和主正文统一为英文，并在分隔线下方附上 `🌐 中文` 折叠区块。后续编辑时，修改上方主正文会以其为新源重译两侧（覆盖折叠区块内的改动）；仅修改 `🌐 中文` 折叠区块则会反向更新上方英文。
- **触发范围**：issue、PR 与评论在创建或编辑时自动翻译（跳过 bot 条目）。来自 fork 的 PR 受权限限制，仅在维护者手动运行 `gh workflow run translation.yml` 时与所有未关闭条目一并补译。
- **仓库配置**：配置 Actions 变量 `TRANSLATE_BASE_URL`（OpenAI 兼容 API 的接口地址，脚本自动拼接 `/chat/completions`）与 `TRANSLATE_MODEL`，以及 Actions secret `TRANSLATE_API_KEY`。工作流始终执行默认分支上的 `scripts/github-translation/`。
