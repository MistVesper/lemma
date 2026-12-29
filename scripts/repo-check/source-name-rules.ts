import path from "node:path";

export const RUST_BIN = /\/src\/bin\/[^/]+\.rs$/u;

const SNAKE_CASE = /^[a-z][a-z0-9_]*$/u;
const PASCAL_CASE = /^[A-Z][A-Za-z0-9]*$/u;
const KEBAB_CASE = /^[a-z][a-z0-9]*(?:-[a-z0-9]+)*$/u;
const HOOK = /^use[A-Z][A-Za-z0-9]*$/u;

export function checkFileName(
    file: string,
    text: string,
    isTest: boolean,
    isScript: boolean,
    problems: string[],
): void {
    const base = path.posix.basename(file);
    const stem = base.split(".")[0] ?? base;
    if (file.endsWith(".rs")) {
        const binary = RUST_BIN.test(file) && KEBAB_CASE.test(stem);
        if (!SNAKE_CASE.test(stem) && !binary) {
            problems.push(`${file}: file name must be snake_case`);
        }
    } else if (file.endsWith(".kt")) {
        if (!PASCAL_CASE.test(stem)) {
            problems.push(`${file}: file name must be PascalCase`);
        }
    } else if (isScript) {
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
