import fs from "node:fs";
import path from "node:path";

import { MESSAGE_DIR, readI18nSources } from "../i18n/read-i18n.ts";
import { ROOT_DIR, git } from "../shared/repository.ts";
import { GLOSSARY_YAML } from "./glossary.ts";
import type { GlossarySource } from "./glossary.ts";
import { collectAllTermEntries } from "./render-glossary.ts";

const GENERATED_ZH_GLOSSARY = "docs/glossary/README.zh.md";
const FENCE = /^\s*(?<fence>`{3,}|~{3,})/u;
const INLINE_CODE = /(?<!`)(?<ticks>`+)(?!`)[\s\S]*?(?<!`)\k<ticks>(?!`)/gu;
const MARKDOWN_LINK_DEST = /\]\([^)]*\)/gu;
const AUTOLINK = /<https?:\/\/[^>]+>/gu;
const LATIN_START = /^[A-Za-z0-9]/u;
const LATIN_END = /[A-Za-z0-9]$/u;

export interface ForbiddenRule {
    en: string;
    zh: string;
    forbid: string;
}

export interface ForbiddenMatch {
    line: number;
    forbid: string;
    zh: string;
    en: string;
}

export function buildForbiddenRules(glossary: GlossarySource): {
    rules: ForbiddenRule[];
    approvedZh: string[];
} {
    const entries = collectAllTermEntries(glossary);
    const rules: ForbiddenRule[] = [];
    const seenRule = new Set<string>();
    const approvedSet = new Set<string>();

    for (const entry of entries) {
        if (entry.zh !== "") {
            approvedSet.add(entry.zh);
        }
        for (const forbid of entry.forbidZh) {
            const key = `${forbid}\0${entry.zh}`;
            if (!seenRule.has(key)) {
                seenRule.add(key);
                rules.push({ en: entry.en, zh: entry.zh, forbid });
            }
        }
    }

    const approvedZh = [...approvedSet].toSorted((a, b) => b.length - a.length);
    return { rules, approvedZh };
}

export function checkForbiddenInText(
    text: string,
    rules: readonly ForbiddenRule[],
    approvedZh: readonly string[],
    isMarkdown: boolean,
): ForbiddenMatch[] {
    const lines = isMarkdown
        ? stripMarkdownProse(text)
        : text.replaceAll("\r\n", "\n").split("\n");
    const matches: ForbiddenMatch[] = [];

    for (const [index, line] of lines.entries()) {
        if (line === "") {
            continue;
        }
        for (const rule of rules) {
            if (matchesForbidden(line, rule.forbid, approvedZh)) {
                matches.push({
                    line: index + 1,
                    forbid: rule.forbid,
                    zh: rule.zh,
                    en: rule.en,
                });
            }
        }
    }
    return matches;
}

export function checkForbiddenTerms(
    glossary: GlossarySource,
    rootDir = ROOT_DIR,
): string[] {
    const { rules, approvedZh } = buildForbiddenRules(glossary);
    const problems: string[] = [];

    for (const section of glossary.sections) {
        for (const entry of section.entries) {
            for (const hit of checkForbiddenInText(
                entry.def.zh,
                rules,
                approvedZh,
                true,
            )) {
                problems.push(
                    `${GLOSSARY_YAML} (${entry.en} def.zh): forbidden "${hit.forbid}"; use "${hit.zh}" (${hit.en})`,
                );
            }
        }
    }

    for (const rel of trackedChineseMarkdown(rootDir)) {
        if (rel === GENERATED_ZH_GLOSSARY) {
            continue;
        }
        const abs = path.join(rootDir, rel);
        if (!fs.existsSync(abs)) {
            continue;
        }
        const text = fs.readFileSync(abs, "utf8");
        for (const hit of checkForbiddenInText(text, rules, approvedZh, true)) {
            problems.push(
                `${rel}:${hit.line}: forbidden "${hit.forbid}"; use "${hit.zh}" (${hit.en})`,
            );
        }
    }

    const messageDir = path.join(rootDir, MESSAGE_DIR);
    if (fs.existsSync(messageDir)) {
        for (const entry of readI18nSources(messageDir)) {
            const values =
                typeof entry.zh === "string"
                    ? [entry.zh]
                    : Object.values(entry.zh);
            const key = entry.keyPath.join(".");
            for (const value of values) {
                for (const hit of checkForbiddenInText(
                    value,
                    rules,
                    approvedZh,
                    false,
                )) {
                    problems.push(
                        `i18n (${key}): forbidden "${hit.forbid}"; use "${hit.zh}" (${hit.en})`,
                    );
                }
            }
        }
    }

    return problems;
}

function trackedChineseMarkdown(rootDir: string): string[] {
    if (rootDir === ROOT_DIR) {
        return git(["ls-files", "*.zh.md"])
            .split("\n")
            .map((line) => line.trim())
            .filter(Boolean);
    }
    return [];
}

function stripMarkdownProse(markdown: string): string[] {
    const lines = markdown.replaceAll("\r\n", "\n").split("\n");
    const stripped: string[] = [];
    let openFence: string | undefined;

    for (const line of lines) {
        const fence = FENCE.exec(line)?.groups?.["fence"];
        if (openFence === undefined) {
            if (fence !== undefined) {
                openFence = fence;
                stripped.push("");
                continue;
            }
            stripped.push(
                line
                    .replaceAll(INLINE_CODE, " ")
                    .replaceAll(MARKDOWN_LINK_DEST, "]()")
                    .replaceAll(AUTOLINK, " "),
            );
        } else {
            stripped.push("");
            if (
                fence !== undefined &&
                fence.startsWith(openFence) &&
                line.trim() === fence
            ) {
                openFence = undefined;
            }
        }
    }
    return stripped;
}

function matchesForbidden(
    line: string,
    forbid: string,
    approvedZh: readonly string[],
): boolean {
    let working = line;
    for (const approved of approvedZh) {
        if (approved.length > forbid.length && approved.includes(forbid)) {
            working = working.replaceAll(approved, " ");
        }
    }
    if (!LATIN_START.test(forbid) && !LATIN_END.test(forbid)) {
        return working.includes(forbid);
    }
    const prefix = LATIN_START.test(forbid) ? "(?<![A-Za-z0-9_])" : "";
    const suffix = LATIN_END.test(forbid) ? "(?![A-Za-z0-9_])" : "";
    return new RegExp(`${prefix}${RegExp.escape(forbid)}${suffix}`, "u").test(
        working,
    );
}
