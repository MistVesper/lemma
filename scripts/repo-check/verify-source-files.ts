import fs from "node:fs";
import path from "node:path";

import { ROOT_DIR, git } from "../shared/repository.ts";
import { checkPathRuleCoverage } from "./architecture-rules.ts";
import { reportProblems } from "./report-problems.ts";
import {
    SOURCE_PATH_RULES,
    checkSourceFile,
    matches,
} from "./source-file-rules.ts";

const SOURCE = /\.(?:rs|py|kt|kts|[cm]?[jt]s|[jt]sx)$/u;
const UNCHECKED = [/^\.agents\//u];
const TEST = [
    /(?:^|\/)tests\//u,
    /\.test\.[cm]?[jt]sx?$/u,
    /\.spec\.[cm]?[jt]sx?$/u,
    /\/src\/(?:test|\w+Test)\//u,
];

const files = git([
    "ls-files",
    "--cached",
    "--others",
    "--exclude-standard",
    "-z",
])
    .split("\0")
    .filter(
        (file) =>
            SOURCE.test(file) &&
            !matches(UNCHECKED, file) &&
            fs.existsSync(path.join(ROOT_DIR, file)),
    )
    .toSorted();
const packageEntries = new Set(
    git(["ls-files", "package.json", "*/package.json"])
        .split("\n")
        .filter(
            (file) => file !== "" && fs.existsSync(path.join(ROOT_DIR, file)),
        )
        .flatMap((file) => entriesOf(file)),
);
const strict = process.argv.includes("--strict");
const problems: string[] = [];
const warnings: string[] = [];
checkPathRuleCoverage(files, SOURCE_PATH_RULES, problems);

for (const file of files) {
    const text = fs
        .readFileSync(path.join(ROOT_DIR, file), "utf8")
        .replaceAll("\r\n", "\n");
    const isTest = matches(TEST, file);
    checkSourceFile(
        file,
        text,
        isTest,
        packageEntries,
        strict,
        problems,
        warnings,
    );
}

warnings.sort((a, b) => a.localeCompare(b, "en", { numeric: true }));
for (const warning of warnings) {
    console.warn(`WARN: ${warning}`);
}

reportProblems(problems, `${files.length} files`);

function entriesOf(manifest: string): string[] {
    const parsed: unknown = JSON.parse(
        fs.readFileSync(path.join(ROOT_DIR, manifest), "utf8"),
    );
    if (typeof parsed !== "object" || parsed === null) {
        return [];
    }
    const { main, exports } = parsed as { main?: unknown; exports?: unknown };
    const dir = path.posix.dirname(manifest);
    return [main, exports]
        .flatMap((value) => targetsOf(value))
        .map((target) => path.posix.join(dir, target));
}

function targetsOf(value: unknown): string[] {
    if (typeof value === "string") {
        return [value];
    }
    if (typeof value === "object" && value !== null) {
        return Object.values(value).flatMap((nested) => targetsOf(nested));
    }
    return [];
}
