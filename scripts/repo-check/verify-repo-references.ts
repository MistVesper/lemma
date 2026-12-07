import { execFileSync } from "node:child_process";
import fs from "node:fs";
import path from "node:path";

import { ROOT_DIR, git, readText } from "../shared/repository.ts";
import {
    checkMarkdownAnchor,
    extractHeadingAnchors,
} from "./markdown-anchors.ts";
import { reportProblems } from "./report-problems.ts";

const FENCE = /^ {0,3}(`{3,}|~{3,})\s*([\w-]*)/u;
const SHELL_FENCES = new Set(["sh", "bash", "shell", "console"]);
const CODE_SPAN = /(`+)(?!`)(.+?)(?<!`)\1(?!`)/gu;
const MD_LINK = /!?\[[^\]]*\]\(([^)]+)\)/gu;
const REF_DEF = /^ {0,3}\[[^\]]+\]:\s*(\S+)/u;
const RECIPE_CALL = /(?<![\w-])just\s+([a-z][a-z0-9-]*)/gu;
const RECIPE_SPAN = /^just\s+([a-z][a-z0-9-]*)/u;
const PLACEHOLDER = /[<>*{}$…]|\.\.\./u;

const recipes = new Set(
    execFileSync("just", ["--summary"], { cwd: ROOT_DIR, encoding: "utf8" })
        .trim()
        .split(/\s+/u),
);

const tracked = git([
    "ls-files",
    "--cached",
    "--others",
    "--exclude-standard",
    "-z",
])
    .split("\0")
    .filter((file) => file !== "" && fs.existsSync(path.join(ROOT_DIR, file)));
const existing = new Set<string>();
for (const file of tracked) {
    const parts = file.split("/");
    for (let end = 1; end <= parts.length; end++) {
        existing.add(parts.slice(0, end).join("/"));
    }
}
const topLevelDirs = new Set(
    tracked
        .filter((file) => file.includes("/"))
        .map((file) => file.split("/")[0]),
);

function repoPath(span: string): string | null {
    if (/\s/u.test(span) || PLACEHOLDER.test(span)) {
        return null;
    }
    const target = span.replace(/[#:].*$/u, "").replace(/\/$/u, "");
    const [first] = target.split("/");
    return target.includes("/") && topLevelDirs.has(first) ? target : null;
}

function ignoredPaths(paths: string[]): Set<string> {
    if (paths.length === 0) {
        return new Set();
    }
    const candidates = paths.flatMap((p) => [p, `${p}/`]);
    let output = "";
    try {
        output = execFileSync(
            "git",
            ["check-ignore", "--no-index", "--stdin"],
            { cwd: ROOT_DIR, encoding: "utf8", input: candidates.join("\n") },
        );
    } catch (error) {
        const status =
            typeof error === "object" && error !== null && "status" in error
                ? error.status
                : undefined;
        if (status !== 1) {
            throw error;
        }
    }
    return new Set(
        output
            .split("\n")
            .filter(Boolean)
            .map((p) => p.replace(/\/$/u, "")),
    );
}

const files = tracked.filter((file) => file.endsWith(".md")).toSorted();
const fileTexts = new Map<string, string>();
const anchorsByFile = new Map<string, Set<string>>();
for (const file of files) {
    const text = readText(file);
    if (text === null) {
        continue;
    }
    fileTexts.set(file, text);
    anchorsByFile.set(file, extractHeadingAnchors(text));
}
const problems: string[] = [];
const pathRefs: { where: string; target: string }[] = [];

function checkRecipe(where: string, name: string): void {
    if (!recipes.has(name)) {
        problems.push(`${where}: unknown recipe \`just ${name}\``);
    }
}

interface Fence {
    marker: string;
    shell: boolean;
}

function openingFence(match: RegExpMatchArray | null): Fence | null {
    const marker = match?.[1];
    const info = match?.[2];
    if (marker === undefined || info === undefined) {
        return null;
    }
    return { marker, shell: SHELL_FENCES.has(info) };
}

function checkShellLine(where: string, line: string): void {
    const command = line.replace(/(^|\s)#.*$/u, "");
    for (const [, name] of command.matchAll(RECIPE_CALL)) {
        if (name !== undefined) {
            checkRecipe(where, name);
        }
    }
}

function checkCodeSpans(where: string, line: string): void {
    for (const [, , raw] of line.matchAll(CODE_SPAN)) {
        if (raw === undefined) {
            continue;
        }
        const span = raw.trim();
        const recipe = span.match(RECIPE_SPAN)?.[1];
        if (recipe !== undefined) {
            checkRecipe(where, recipe);
        }
        const target = repoPath(span);
        if (target !== null && !existing.has(target)) {
            pathRefs.push({ where, target });
        }
    }
}

function checkHref(file: string, index: number, rawHref: string): void {
    const where = `${file}:${index + 1}`;
    const href = rawHref.trim().replaceAll(/^<|>$/gu, "").split(/\s+/u)[0];
    if (
        href === undefined ||
        href === "" ||
        /^(?:https?:|mailto:)/u.test(href)
    ) {
        return;
    }
    const hashIdx = href.indexOf("#");
    const rel = hashIdx === -1 ? href : href.slice(0, hashIdx);
    const fragment = hashIdx === -1 ? "" : href.slice(hashIdx + 1);

    let targetFile = file;
    if (rel !== "") {
        const resolved = path.posix
            .normalize(path.posix.join(path.posix.dirname(file), rel))
            .replace(/\/$/u, "");
        if (!existing.has(resolved)) {
            problems.push(`${where}: broken Markdown link \`${href}\``);
            return;
        }
        if (
            file.endsWith(".zh.md") &&
            index >= 3 &&
            resolved.endsWith(".md") &&
            !resolved.endsWith(".zh.md") &&
            existing.has(resolved.replace(/\.md$/u, ".zh.md"))
        ) {
            problems.push(
                `${where}: Chinese doc link \`${href}\` must target its .zh.md pair`,
            );
        }
        targetFile = resolved;
    }

    if (fragment !== "") {
        const anchorProblem = checkMarkdownAnchor(
            where,
            href,
            targetFile,
            fragment,
            anchorsByFile,
        );
        if (anchorProblem !== null) {
            problems.push(anchorProblem);
        }
    }
}

function checkMarkdownLinks(file: string, index: number, line: string): void {
    const refMatch = line.match(REF_DEF);
    if (refMatch?.[1] !== undefined) {
        checkHref(file, index, refMatch[1]);
        return;
    }
    const stripped = line.replaceAll(CODE_SPAN, "");
    for (const [, rawHref] of stripped.matchAll(MD_LINK)) {
        if (rawHref !== undefined) {
            checkHref(file, index, rawHref);
        }
    }
}

function checkSkills(): void {
    const skillFiles = tracked.filter((file) =>
        /^\.agents\/skills\/[^/]+\/SKILL\.md$/u.test(file),
    );
    for (const file of skillFiles) {
        const dirName = file.split("/")[2] ?? "";
        if (!dirName.startsWith("lemma-")) {
            problems.push(
                `${file}: skill directory must use the lemma- prefix`,
            );
        }
        const text = readText(file) ?? "";
        const fm = /^---\n([\s\S]*?)\n---\n/u.exec(text)?.[1];
        if (fm === undefined) {
            problems.push(`${file}: missing YAML frontmatter`);
            continue;
        }
        const name = /^name:\s*(\S+)\s*$/mu.exec(fm)?.[1];
        const desc = /^description:\s*(.+)$/mu.exec(fm)?.[1]?.trim();
        if (name !== dirName) {
            problems.push(
                `${file}: frontmatter name "${name ?? ""}" must match directory "${dirName}"`,
            );
        }
        if (desc === undefined || desc === "") {
            problems.push(`${file}: frontmatter description must be non-empty`);
        }
    }
}

for (const [file, text] of fileTexts) {
    const lines = text.split("\n");
    let fence: Fence | null = null;
    for (const [index, line] of lines.entries()) {
        const where = `${file}:${index + 1}`;
        const fenceMatch = line.match(FENCE);
        if (fence === null) {
            fence = openingFence(fenceMatch);
            if (fence === null) {
                checkCodeSpans(where, line);
                checkMarkdownLinks(file, index, line);
            }
        } else if (
            fenceMatch !== null &&
            line.trim().startsWith(fence.marker)
        ) {
            fence = null;
        } else if (fence.shell) {
            checkShellLine(where, line);
        }
    }
}

const ignored = ignoredPaths([...new Set(pathRefs.map((ref) => ref.target))]);
for (const { where, target } of pathRefs) {
    if (!ignored.has(target)) {
        problems.push(`${where}: missing path \`${target}\``);
    }
}

checkSkills();

reportProblems(problems, `${files.length} files`);
