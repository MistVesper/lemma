import fs from "node:fs";
import path from "node:path";

import { ROOT_DIR } from "../shared/repository.ts";
import type { PathRule } from "./path-rules.ts";
import { RUST_BIN, checkFileName } from "./source-name-rules.ts";

const SOFT_MAX_LINES = 300;
const HARD_MAX_LINES = 500;
const SCRIPT = /\.(?:[cm]?[jt]s|[jt]sx)$/u;
const GRADLE_BUILD_CONFIG = /\.gradle\.kts$/u;
const JS_BUILD_CONFIG = /(?:^|\/)[^/]+\.config\.[cm]?[jt]s$/u;
const RUST_BUILD_CONFIG = /(?:^|\/)build\.rs$/u;
const BUILD_CONFIG = [GRADLE_BUILD_CONFIG, JS_BUILD_CONFIG, RUST_BUILD_CONFIG];
const TEST_DIR = /(?:^|\/)tests\//u;
const UNIT_TEST_FILE = /\.test\.[cm]?[jt]sx?$/u;
const SPEC_TEST_FILE = /\.spec\.[cm]?[jt]sx?$/u;
const ANDROID_TEST_SRC = /\/src\/test\//u;
const TEST_FILES = [TEST_DIR, UNIT_TEST_FILE, SPEC_TEST_FILE, ANDROID_TEST_SRC];
const FEATURE_BARREL_ENTRY = /^web\/src\/features\/[^/]+\/index\.ts$/u;
const UI_BARREL_ENTRY = /^web\/src\/ui\/index\.ts$/u;
const BARREL_ENTRIES = [FEATURE_BARREL_ENTRY, UI_BARREL_ENTRY];
const UI_PRIMITIVE_COMPONENT = /^web\/src\/ui\/primitives\/.+\.tsx$/u;
const COMMENT = /\/\*[\s\S]*?\*\/|\/\/.*$/gmu;
const RE_EXPORT =
    /export\s+(?:type\s+)?(?:\*(?:\s+as\s+\w+)?|\{[^}]*\})\s+from\s+["'][^"']+["']\s*;?/gu;
const RUST_TEST_MODULE = /^#\[cfg\(test\)\]\nmod tests \{\n/mu;
const DEFERRED_MARKER = new RegExp(
    [
        String.raw`\b(?:T`,
        "ODO|F",
        "IXME|X",
        "XX|H",
        String.raw`ACK)\b|\[D`,
        "EBUG-",
    ].join(""),
    "u",
);
const CATCH_ALL_SEGMENT = /^(?:utils?|helpers?|misc|common)$/iu;
const RUST_INTEGRATION_COMMON =
    /^crates\/lemma-[^/]+\/tests\/common\/mod\.rs$/u;
const ENCAPSULATED_COMPONENT = /^web\/src\/(?!ui\/primitives\/).+\.tsx$/u;
const E2E_JOURNEY_SPEC = /^e2e\/journeys\/.+\.spec\.ts$/u;
const STYLE_PROP = /\b(?:className|style)\s*\??\s*:/u;

export const SOURCE_PATH_RULES: readonly PathRule[] = [
    { name: "FEATURE_BARREL_ENTRY", pattern: FEATURE_BARREL_ENTRY },
    { name: "UI_BARREL_ENTRY", pattern: UI_BARREL_ENTRY },
    { name: "UI_PRIMITIVE_COMPONENT", pattern: UI_PRIMITIVE_COMPONENT },
    { name: "RUST_INTEGRATION_COMMON", pattern: RUST_INTEGRATION_COMMON },
    { name: "ENCAPSULATED_COMPONENT", pattern: ENCAPSULATED_COMPONENT },
    { name: "E2E_JOURNEY_SPEC", pattern: E2E_JOURNEY_SPEC },
    { name: "RUST_BIN", pattern: RUST_BIN },
    { name: "GRADLE_BUILD_CONFIG", pattern: GRADLE_BUILD_CONFIG },
    { name: "JS_BUILD_CONFIG", pattern: JS_BUILD_CONFIG },
    { name: "RUST_BUILD_CONFIG", pattern: RUST_BUILD_CONFIG },
    { name: "TEST_DIR", pattern: TEST_DIR },
    { name: "UNIT_TEST_FILE", pattern: UNIT_TEST_FILE },
    { name: "SPEC_TEST_FILE", pattern: SPEC_TEST_FILE },
    { name: "ANDROID_TEST_SRC", pattern: ANDROID_TEST_SRC },
];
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
    strict: boolean,
    problems: string[],
    warnings: string[],
): void {
    checkLength(file, text, isTest, strict, problems, warnings);
    checkFileName(file, text, isTest, SCRIPT.test(file), problems);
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

export function isTestFile(file: string): boolean {
    return matches(TEST_FILES, file);
}

function matches(patterns: readonly RegExp[], value: string): boolean {
    return patterns.some((pattern) => pattern.test(value));
}

function checkLength(
    file: string,
    text: string,
    isTest: boolean,
    strict: boolean,
    problems: string[],
    warnings: string[],
): void {
    if (isTest || matches(BUILD_CONFIG, file)) {
        return;
    }
    const body = file.endsWith(".rs") ? rustProductionText(text) : text;
    const lines =
        body === "" ? 0 : body.split("\n").length - Number(body.endsWith("\n"));
    const limit = strict ? SOFT_MAX_LINES : HARD_MAX_LINES;
    if (lines > limit) {
        problems.push(`${file}: ${lines} lines, over the ${limit}-line limit`);
    } else if (lines > SOFT_MAX_LINES) {
        warnings.push(
            `${file}: ${lines} lines, over the ${SOFT_MAX_LINES}-line soft target (hard limit ${HARD_MAX_LINES})`,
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

function checkTestPlacement(file: string, problems: string[]): void {
    if (E2E_JOURNEY_SPEC.test(file)) {
        return;
    }
    const dir = path.posix.dirname(file);
    const subject = path.posix
        .basename(file)
        .replace(/\.(?:test|spec)\.[cm]?[jt]sx?$/u, "");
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
        !matches(BARREL_ENTRIES, file)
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
    const segments = [
        ...parts.slice(0, -1),
        (parts.at(-1) ?? "").split(".")[0] ?? "",
    ];
    if (segments.some((part) => CATCH_ALL_SEGMENT.test(part))) {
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
        if (!/--\s+\S/u.test(match[1] ?? "")) {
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
        const prop = (match[2] ?? "").slice(1);
        const backing = new RegExp(String.raw`\bval\s+${prop}\b`, "u");
        if (match[1] === undefined || prop === "" || !backing.test(text)) {
            problems.push(
                `${file}: underscore prefix is reserved for a private backing property _${prop} paired with val ${prop}`,
            );
        }
    }
}
