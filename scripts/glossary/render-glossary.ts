import type {
    DomainSection,
    GlossarySource,
    TermEntry,
    TermGroup,
} from "./glossary.ts";

export type Lang = "en" | "zh";

export function renderGlossaryMarkdown(
    glossary: GlossarySource,
    lang: Lang,
): string {
    const lines: string[] =
        lang === "en"
            ? [
                  "# Glossary",
                  "",
                  "English | [中文](README.zh.md)",
                  "",
                  "Generated from [glossary.yaml](glossary.yaml) (`just glossary-gen`). Cross-crate contracts live in [architecture.md](../architecture.md); single-crate contracts live in each crate's `//!` and `///` doc comments.",
              ]
            : [
                  "# 术语表",
                  "",
                  "[English](README.md) | 中文",
                  "",
                  "由 [glossary.yaml](glossary.yaml) 生成（`just glossary-gen`）。跨 crate 契约见 [architecture.zh.md](../architecture.zh.md)；单个 crate 的契约见对应 crate 的 `//!` 与 `///` 文档注释。",
              ];

    for (const section of glossary.sections) {
        lines.push("", ...renderDomainSection(section, lang));
    }

    lines.push("", ...renderTerminologySection(glossary, lang), "");
    return lines.join("\n");
}

export function terminologyMatches(
    glossary: GlossarySource,
    text: string,
    side: Lang,
): string {
    const candidates = collectAllTermEntries(glossary);
    const matches = candidates.filter((entry) => {
        const term = side === "en" ? entry.en : entry.zh;
        if (term === "") {
            return false;
        }
        const flags = /\p{Lu}/u.test(term) ? "u" : "iu";
        const pattern = `(^|[^\\p{Script=Latin}])${RegExp.escape(term)}(?:e?s)?($|[^\\p{Script=Latin}])`;
        return new RegExp(pattern, flags).test(text);
    });
    if (matches.length === 0) {
        return "No listed term occurs in the changed text.";
    }
    const header = "| English | 中文 | 不要译作 | 备注 |";
    const rule = "| --- | --- | --- | --- |";
    const rows = matches.map((entry) =>
        formatRow([
            entry.en,
            entry.zh,
            entry.forbidZh.join("、"),
            entry.note === undefined ? "" : entry.note.zh,
        ]),
    );
    return [header, rule, ...rows].join("\n");
}

function renderDomainSection(section: DomainSection, lang: Lang): string[] {
    const heading = `## ${section.title[lang]}`;
    const header =
        lang === "en"
            ? "| Term | Chinese | Definition | Anchors |"
            : "| 术语 | 英文 | 定义 | 代码锚点 |";
    const rule = "| --- | --- | --- | --- |";
    const rows = section.entries.map((entry) => {
        const anchors = entry.anchors.map((a) => `\`${a}\``).join(", ");
        if (lang === "en") {
            return formatRow([
                `**${entry.en}**`,
                entry.zh,
                entry.def.en,
                anchors,
            ]);
        }
        return formatRow([`**${entry.zh}**`, entry.en, entry.def.zh, anchors]);
    });
    return [heading, "", header, rule, ...rows];
}

function renderTerminologySection(
    glossary: GlossarySource,
    lang: Lang,
): string[] {
    const intro =
        lang === "en"
            ? [
                  "## Terminology",
                  "",
                  "Bilingual translation and UI wording rules shared across documentation and client locales:",
                  "",
                  "- Use the `Chinese` column in Simplified Chinese prose; when it matches `English`, keep the English term untranslated.",
                  "- Never use renderings listed under `Do not use`.",
                  "- Keep lowercase English-retained terms lowercase in running prose; capitalize at the start of headings, table cells, paragraphs, or bold lead-ins.",
                  "- Keep code identifiers, commands, paths, and fenced code blocks verbatim.",
                  "- Follow surrounding precedent for unlisted terms; with no precedent, keep English and note it in the commit body for addition to [glossary.yaml](glossary.yaml).",
              ]
            : [
                  "## 术语译法",
                  "",
                  "文档与客户端界面共用的中英术语与译法规则：",
                  "",
                  '- 中文正文使用"中文"列的用词；该列为英文时保留英文不翻译。',
                  '- "不要译作"列为禁止使用的译法。',
                  "- 英文类术语在正文中小写；位于标题、表格单元格、段落或加粗引导语开头时首字母大写。",
                  "- 代码标识符、命令、路径与围栏代码块保持原样。",
                  "- 未列出的术语先沿用周围文档已有的译法；没有先例时保留英文，并在提交说明中注明以便加入 [glossary.yaml](glossary.yaml)。",
              ];

    const groups = mergedTerminologyGroups(glossary);
    const lines = [...intro];
    for (const group of groups) {
        lines.push("", ...renderTermGroup(group, lang));
    }
    return lines;
}

function renderTermGroup(group: TermGroup, lang: Lang): string[] {
    const heading = `### ${group.title[lang]}`;
    const header =
        lang === "en"
            ? "| English | Chinese | Do not use | Notes |"
            : "| English | 中文 | 不要译作 | 备注 |";
    const rule = "| --- | --- | --- | --- |";
    const rows = group.entries.map((entry) => {
        const forbid = entry.forbidZh.join("、");
        const note = entry.note === undefined ? "" : entry.note[lang];
        return formatRow([entry.en, entry.zh, forbid, note]);
    });
    return [heading, "", header, rule, ...rows];
}

function mergedTerminologyGroups(glossary: GlossarySource): TermGroup[] {
    const domainEnglish: TermEntry[] = [];
    const domainChinese: TermEntry[] = [];
    for (const section of glossary.sections) {
        for (const entry of section.entries) {
            if (entry.en === entry.zh) {
                domainEnglish.push({
                    en: entry.en,
                    zh: entry.zh,
                    forbidZh: entry.forbidZh,
                });
            } else if (entry.forbidZh.length > 0 || entry.termTable) {
                domainChinese.push({
                    en: entry.en,
                    zh: entry.zh,
                    forbidZh: entry.forbidZh,
                });
            }
        }
    }
    return glossary.terminology.map((group) => {
        if (group.id === "english_terms") {
            return {
                ...group,
                entries: mergeSorted(group.entries, domainEnglish),
            };
        }
        if (group.id === "chinese_terms") {
            return {
                ...group,
                entries: mergeSorted(group.entries, domainChinese),
            };
        }
        return group;
    });
}

function mergeSorted(
    base: readonly TermEntry[],
    extra: readonly TermEntry[],
): TermEntry[] {
    const seen = new Set(base.map((e) => e.en.toLowerCase()));
    const combined = [
        ...base,
        ...extra.filter((e) => !seen.has(e.en.toLowerCase())),
    ];
    return combined.toSorted((a, b) =>
        a.en.toLowerCase().localeCompare(b.en.toLowerCase()),
    );
}

export function collectAllTermEntries(glossary: GlossarySource): TermEntry[] {
    const groups = mergedTerminologyGroups(glossary);
    const listed = groups.flatMap((g) => g.entries);
    const seen = new Set(listed.map((e) => `${e.en}\0${e.zh}`));
    const extraDomain: TermEntry[] = [];
    for (const section of glossary.sections) {
        for (const entry of section.entries) {
            const key = `${entry.en}\0${entry.zh}`;
            if (!seen.has(key)) {
                seen.add(key);
                extraDomain.push({
                    en: entry.en,
                    zh: entry.zh,
                    forbidZh: entry.forbidZh,
                });
            }
        }
    }
    return [...listed, ...extraDomain];
}

function formatRow(cells: readonly string[]): string {
    const formatted = cells.map((cell) => {
        const escaped = escapeCell(cell);
        return escaped === "" ? " " : ` ${escaped} `;
    });
    return `|${formatted.join("|")}|`;
}

function escapeCell(value: string): string {
    return value.replaceAll("|", String.raw`\|`);
}
