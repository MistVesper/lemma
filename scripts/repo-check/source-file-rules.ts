import fs from "node:fs";
import path from "node:path";

import { ROOT_DIR } from "../shared/repository.ts";

const MAX_LINES = 300;
const SCRIPT = /\.(?:[cm]?[jt]s|[jt]sx)$/u;
const BUILD_CONFIG = [
    /\.gradle\.kts$/u,
    /(?:^|\/)[^/]+\.config\.[cm]?[jt]s$/u,
    /(?:^|\/)build\.rs$/u,
];
const SNAKE_CASE = /^[a-z][a-z0-9_]*$/u;
const PASCAL_CASE = /^[A-Z][A-Za-z0-9]*$/u;
const KEBAB_CASE = /^[a-z][a-z0-9]*(?:-[a-z0-9]+)*$/u;
const HOOK = /^use[A-Z][A-Za-z0-9]*$/u;
const BARREL_ENTRY = /^web\/src\/(?:features\/[^/]+|ui)\/index\.ts$/u;
const UI_PRIMITIVE_COMPONENT = /^web\/src\/ui\/primitives\/.+\.tsx$/u;
const COMMENT = /\/\*[\s\S]*?\*\/|\/\/.*$/gmu;
const RE_EXPORT =
    /export\s+(?:type\s+)?(?:\*(?:\s+as\s+\w+)?|\{[^}]*\})\s+from\s+["'][^"']+["']\s*;?/gu;
const RUST_TEST_MODULE = /^#\[cfg\(test\)\]\nmod tests \{\n/mu;
const DEFERRED_MARKER = new RegExp(
    [String.raw`\b(?:T`, "ODO|F", "IXME|X", "XX|H", String.raw`ACK)\b|\[D`, "EBUG-"].join(""),
    "u",
);
const CATCH_ALL_SEGMENT = /^(?:utils?|helpers?|misc|common)$/iu;
const RUST_INTEGRATION_COMMON = /^crates\/lemma-[^/]+\/tests\/common\/mod\.rs$/u;
const ENCAPSULATED_COMPONENT =
    /^web\/src\/(?!ui\/(?:primitives|icons)\/).+\.tsx$/u;
const STYLE_PROP = /\b(?:className|style)\s*\??\s*:/u;

export const SOURCE_PATH_RULES = [
    { name: "BARREL_ENTRY", pattern: BARREL_ENTRY },
    { name: "UI_PRIMITIVE_COMPONENT", pattern: UI_PRIMITIVE_COMPONENT },
    { name: "RUST_INTEGRATION_COMMON", pattern: RUST_INTEGRATION_COMMON },
    { name: "ENCAPSULATED_COMPONENT", pattern: ENCAPSULATED_COMPONENT },
] as const;
const OXLINT_DISABLE =
    /^\s*\/\/\s*oxlint-disable(?:-next-line|-line)?\b(.*)$/gmu;
const KOTLIN_PACKAGE = /^package\s+([A-Za-z0-9_.]+)/mu;
const VALID_KOTLIN_PACKAGE = /^[a-z][a-z0-9]*(?:\.[a-z][a-z0-9]*)*$/u;
const KOTLIN_UNDERSCORE_PROP = /\b(private\s+)?(?:val|var)\s+(_\w+)/gu;

export function checkSourceFile(
    file: string,
    text: string,
    isTest: boolean,
    packageEntries: ReadonlySet<string>,
    problems: string[],
): void {
    checkLength(file, text, isTest, problems);
    checkName(file, text, isTest, problems);
    checkBannedSegments(file, problems);
    checkMarkers(file, text, problems);
    if (SCRIPT.test(file)) {
        checkOxlintSuppression(file, text, problems);
        if (isTest) {
            checkTestPlacement(file, problems);
        } else {
            checkReExport(file, text, packageEntries, problems);
            checkComponentProps(file, text, problems);
        }
    } else if (file.endsWith(".kt")) {
        if (file.endsWith("Test.kt") && !isTest) {
            problems.push(
                `${file}: a Kotlin test belongs in a test source set`,
            );
        }
        checkKotlin(file, text, problems);
    } else if (file.endsWith(".rs")) {
        if (/\/src\/(?:.+\/)?mod\.rs$/u.test(file)) {
            problems.push(`${file}: use foo.rs beside foo/ instead of mod.rs`);
        }
        checkRustTests(file, text, problems);
    }
}

export function matches(patterns: readonly RegExp[], value: string): boolean {
    return patterns.some((pattern) => pattern.test(value));
}

function checkLength(
    file: string,
    text: string,
    isTest: boolean,
    problems: string[],
): void {
    if (isTest || matches(BUILD_CONFIG, file)) {
        return;
    }
    const body = file.endsWith(".rs") ? rustProductionText(text) : text;
    const lines =
        body === "" ? 0 : body.split("\n").length - Number(body.endsWith("\n"));
    if (lines > MAX_LINES) {
        problems.push(
            `${file}: ${lines} lines, over the ${MAX_LINES}-line limit`,
        );
    }
}

function rustProductionText(text: string): string {
    const match = RUST_TEST_MODULE.exec(text);
    if (
        match === null ||
        text.indexOf("\n}\n", match.index) + 3 !== text.length
    ) {
        return text;
    }
    const prefix = text.slice(0, match.index).replace(/\n+$/u, "");
    return prefix === "" ? "" : `${prefix}\n`;
}

function checkName(
    file: string,
    text: string,
    isTest: boolean,
    problems: string[],
): void {
    const base = path.posix.basename(file);
    const stem = base.split(".")[0] ?? base;
    if (/\.(?:rs|py|proto)$/u.test(file)) {
        const binary =
            /\/src\/bin\/[^/]+\.rs$/u.test(file) && KEBAB_CASE.test(stem);
        if (!SNAKE_CASE.test(stem) && !binary) {
            problems.push(`${file}: file name must be snake_case`);
        }
    } else if (file.endsWith(".kt")) {
        if (!PASCAL_CASE.test(stem)) {
            problems.push(`${file}: file name must be PascalCase`);
        }
    } else if (SCRIPT.test(file)) {
        checkScriptName(file, stem, text, isTest, problems);
    }
}

function checkScriptName(
    file: string,
    stem: string,
    text: string,
    isTest: boolean,
    problems: string[],
): void {
    if (PASCAL_CASE.test(stem)) {
        if (!file.endsWith("x")) {
            problems.push(
                `${file}: a PascalCase name is reserved for component files (.tsx)`,
            );
        } else if (!isTest && !exportsName(text, stem)) {
            problems.push(
                `${file}: a component file must export a component named ${stem}`,
            );
        }
    } else if (stem.startsWith("use-")) {
        problems.push(
            `${file}: a hook file is named after its hook in camelCase (useThing.ts)`,
        );
    } else if (!KEBAB_CASE.test(stem) && !HOOK.test(stem)) {
        problems.push(
            `${file}: file name must be kebab-case, useThing for a hook, or PascalCase for a component`,
        );
    }
}

function exportsName(text: string, name: string): boolean {
    const declaration = new RegExp(
        String.raw`export\s+(?:default\s+)?(?:async\s+)?(?:function|const|let|class)\s+${name}\b`,
        "u",
    );
    const list = new RegExp(
        String.raw`export\s*\{[^}]*\b${name}\b[^}]*\}`,
        "u",
    );
    return declaration.test(text) || list.test(text);
}

function checkTestPlacement(file: string, problems: string[]): void {
    const dir = path.posix.dirname(file);
    const subject = path.posix
        .basename(file)
        .replace(/\.test\.[cm]?[jt]sx?$/u, "");
    const candidates = ["ts", "tsx", "mts", "js", "mjs"].map(
        (ext) => `${subject}.${ext}`,
    );
    const hasSubject = [...candidates, subject].some((name) =>
        fs.existsSync(path.join(ROOT_DIR, dir, name)),
    );
    if (!hasSubject) {
        problems.push(
            `${file}: a test sits beside the module it tests (${subject}.ts)`,
        );
    }
}

function checkReExport(
    file: string,
    text: string,
    packageEntries: ReadonlySet<string>,
    problems: string[],
): void {
    const code = text.replaceAll(COMMENT, "");
    if (
        code.trim() !== "" &&
        code.replaceAll(RE_EXPORT, "").trim() === "" &&
        !packageEntries.has(file) &&
        !BARREL_ENTRY.test(file)
    ) {
        problems.push(
            `${file}: re-export-only module; import from the defining modules instead`,
        );
    }
}

function checkRustTests(file: string, text: string, problems: string[]): void {
    const markers = text.match(/^#\[cfg\(test\)\]$/gmu)?.length ?? 0;
    if (markers === 0) {
        return;
    }
    const match = RUST_TEST_MODULE.exec(text);
    const closing = match === null ? -1 : text.indexOf("\n}\n", match.index);
    if (markers > 1 || match === null || closing + 3 !== text.length) {
        problems.push(
            `${file}: unit tests belong in one #[cfg(test)] mod tests, the last item in the file`,
        );
    }
}

function checkBannedSegments(file: string, problems: string[]): void {
    if (RUST_INTEGRATION_COMMON.test(file)) {
        return;
    }
    const parts = file.split("/");
    const stem = (parts.at(-1) ?? "").split(".")[0] ?? "";
    const dirs = parts.slice(0, -1);
    if ([...dirs, stem].some((part) => CATCH_ALL_SEGMENT.test(part))) {
        problems.push(
            `${file}: name modules and directories after their responsibility instead of utils, helpers, misc, or common`,
        );
    }
}

function checkMarkers(file: string, text: string, problems: string[]): void {
    const match = DEFERRED_MARKER.exec(text);
    if (match !== null) {
        problems.push(
            `${file}: remove ${match[0]} marker; track deferred work in GitHub issues`,
        );
    }
}

function checkOxlintSuppression(
    file: string,
    text: string,
    problems: string[],
): void {
    for (const match of text.matchAll(OXLINT_DISABLE)) {
        const rest = match[1] ?? "";
        if (!/--\s+\S/u.test(rest)) {
            problems.push(
                `${file}: oxlint-disable comment must state a reason after --`,
            );
        }
    }
}

function checkComponentProps(
    file: string,
    text: string,
    problems: string[],
): void {
    if (
        ENCAPSULATED_COMPONENT.test(file) &&
        STYLE_PROP.test(text.replaceAll(COMMENT, ""))
    ) {
        problems.push(
            `${file}: feature and composite components take no className or style prop`,
        );
    }
}

function checkKotlin(file: string, text: string, problems: string[]): void {
    const pkg = KOTLIN_PACKAGE.exec(text)?.[1];
    if (pkg !== undefined && !VALID_KOTLIN_PACKAGE.test(pkg)) {
        problems.push(
            `${file}: Kotlin package name must use lowercase concatenated words`,
        );
    }
    for (const match of text.matchAll(KOTLIN_UNDERSCORE_PROP)) {
        const isPrivate = match[1] !== undefined;
        const prop = (match[2] ?? "").slice(1);
        const backing = new RegExp(String.raw`\bval\s+${prop}\b`, "u");
        if (!isPrivate || prop === "" || !backing.test(text)) {
            problems.push(
                `${file}: underscore prefix is reserved for a private backing property _${prop} paired with val ${prop}`,
            );
        }
    }
}
