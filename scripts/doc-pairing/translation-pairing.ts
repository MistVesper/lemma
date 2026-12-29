import fs from "node:fs";
import path from "node:path";

import type { PathRule } from "../repo-check/path-rules.ts";
import { ROOT_DIR, git } from "../shared/repository.ts";

export interface Pair {
    en: string;
    zh: string;
    record: string;
}

const GENERATED_PAIR_RULES: readonly PathRule[] = [
    { name: "DOC_PAIRING_GLOSSARY", pattern: /^docs\/glossary\/README\.md$/u },
    {
        name: "DOC_PAIRING_FEATURES_MATRIX",
        pattern: /^docs\/features\/matrix\.md$/u,
    },
];

const EXCLUDED_ONLY_RULES: readonly PathRule[] = [
    { name: "DOC_PAIRING_SKILLS", pattern: /^\.agents\/skills\//u },
    { name: "DOC_PAIRING_AGENTS_MD", pattern: /(^|\/)AGENTS\.md$/u },
];

export const DOC_PAIRING_PATH_RULES: readonly PathRule[] = [
    ...EXCLUDED_ONLY_RULES,
    ...GENERATED_PAIR_RULES,
];

const GENERATED_PAIRS = GENERATED_PAIR_RULES.map(({ pattern }) => pattern);
const EXCLUDED = DOC_PAIRING_PATH_RULES.map(({ pattern }) => pattern);

export const isExcluded = (file: string): boolean =>
    EXCLUDED.some((pattern) => pattern.test(file));

export const isGeneratedPair = (file: string): boolean =>
    GENERATED_PAIRS.some((pattern) => pattern.test(file));

export function pairOf(arg: string): Pair {
    const file = path
        .relative(ROOT_DIR, path.resolve(arg))
        .split(path.sep)
        .join("/");
    const stem = file.replace(/(\.zh)?\.md$|\.pairing\.yaml$/u, "");
    return {
        en: `${stem}.md`,
        zh: `${stem}.zh.md`,
        record: `${stem}.pairing.yaml`,
    };
}

export function listPairs(): Pair[] {
    const files = git([
        "ls-files",
        "--cached",
        "--others",
        "--exclude-standard",
        "-z",
        "--",
        "*.md",
        "*.pairing.yaml",
    ])
        .split("\0")
        .filter(
            (file) => file !== "" && fs.existsSync(path.join(ROOT_DIR, file)),
        );
    const pairs = new Map<string, Pair>();
    for (const file of files) {
        const pair = pairOf(path.join(ROOT_DIR, file));
        pairs.set(pair.en, pair);
    }
    return [...pairs.values()].toSorted((a, b) => a.en.localeCompare(b.en));
}
