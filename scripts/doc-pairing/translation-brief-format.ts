import { GLOSSARY_YAML, readGlossary } from "../glossary/glossary.ts";
import { terminologyMatches } from "../glossary/render-glossary.ts";
import { readText } from "../shared/repository.ts";
import type { Pair } from "./translation-pairing.ts";
import { splitSections } from "./translation-sections.ts";
import type { Section } from "./translation-sections.ts";

const CONTRACT = "docs/i18n/README.md#the-pairing-contract";

export type Side = "en" | "zh";

export interface Confirmed {
    sha: string;
    date: string;
    sections: Section[];
}

export function requireText(file: string): string {
    const text = readText(file);
    if (text === null) {
        throw new Error(`${file} is required to build the translation brief`);
    }
    return text;
}

export function fenced(text: string, info = "markdown"): string {
    const longest = Math.max(
        2,
        ...(text.match(/`+/gu) ?? []).map((run) => run.length),
    );
    const fence = "`".repeat(longest + 1);
    return `${fence}${info}\n${text}\n${fence}`;
}

export const sectionText = (section: Section): string =>
    section.lines.join("\n").trim();

export const sideHashes = (text: string): string[] =>
    splitSections(text)
        .map((section) => section.hash)
        .filter((hash): hash is string => Boolean(hash));

export const sameList = (
    left: readonly (string | undefined)[],
    right: readonly (string | undefined)[],
): boolean =>
    left.length === right.length &&
    left.every((value, index) => value === right[index]);

export function terminologyRows(text: string, side: Side): string {
    return terminologyMatches(readGlossary(), text, side);
}

export const rules = (pair: Pair): string[] => [
    "## Rules",
    "",
    `- Structure, code blocks, links, and the language switcher follow [the pairing contract](${CONTRACT}).`,
    `- Render every listed term as [${GLOSSARY_YAML}](${GLOSSARY_YAML}) specifies.`,
    `- Then record and check the pair: \`just docs-pairing ${pair.en}\`, then \`just docs-pairing-check ${pair.en}\`.`,
];

export const wholeDocumentBrief = (
    pair: Pair,
    label: string,
    task: string,
    termsText: string,
    sourceSide: Side,
    extra: string[] = [],
): string[] => [
        `# Translation brief: ${pair.en}`,
        "",
        `**${label}.** ${task}`,
        ...extra,
        "",
        "## Terminology",
        "",
        terminologyRows(termsText, sourceSide),
        "",
        ...rules(pair),
    ];
