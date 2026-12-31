export const SURFACE_FUNCTION_FILE =
    "crates/lemma-surface/src/surface_function.rs";
export const UNIFFI_SURFACE_FILE = "crates/lemma-uniffi/src/surface.rs";

const UNIFFI_EXPORT_ATTR = /^uniffi::export(?:\s*\(|$)/u;
const PUB_FN_DECL =
    /^pub(?:\([^)]*\))?\s+(?:async\s+)?fn\s+([a-z_][a-z0-9_]*)\s*[<(]/u;
const OTHER_ITEM_DECL =
    /^(?:(?:unsafe\s+)?impl|(?:pub(?:\([^)]*\))?\s+)?(?:struct|enum|trait|mod|type|static|const|use))\b/u;

/**
 * Checks that the stateless functions dispatched by `SurfaceFunction` in
 * `lemma-surface` match `SurfaceFunctionResult` and the `#[uniffi::export]`
 * free functions in `lemma-uniffi`.
 */
export function checkSurfaceExportParity(
    surfaceFunctionText: string,
    uniffiSurfaceText: string,
    problems: string[],
): void {
    const surfaceCode = stripRustCommentsAndStrings(surfaceFunctionText);
    const uniffiCode = stripRustCommentsAndStrings(uniffiSurfaceText);

    const functionVariants = extractEnumVariants(
        surfaceCode,
        "SurfaceFunction",
    );
    const resultVariants = extractEnumVariants(
        surfaceCode,
        "SurfaceFunctionResult",
    );
    if (functionVariants === null || functionVariants.length === 0) {
        problems.push(
            `${SURFACE_FUNCTION_FILE}: missing or empty pub enum SurfaceFunction`,
        );
        return;
    }
    if (resultVariants === null || resultVariants.length === 0) {
        problems.push(
            `${SURFACE_FUNCTION_FILE}: missing or empty pub enum SurfaceFunctionResult`,
        );
        return;
    }

    const functionVariantSet = new Set(functionVariants);
    const resultVariantSet = new Set(resultVariants);
    for (const variant of functionVariants) {
        if (!resultVariantSet.has(variant)) {
            problems.push(
                `${SURFACE_FUNCTION_FILE}: SurfaceFunction::${variant} has no matching SurfaceFunctionResult variant`,
            );
        }
    }
    for (const variant of resultVariants) {
        if (!functionVariantSet.has(variant)) {
            problems.push(
                `${SURFACE_FUNCTION_FILE}: SurfaceFunctionResult::${variant} has no matching SurfaceFunction variant`,
            );
        }
    }

    const wasmExports = functionVariants.map(pascalToSnake);
    const uniffiExports = extractUniffiExportedFunctions(uniffiCode);
    if (uniffiExports.length === 0) {
        problems.push(
            `${UNIFFI_SURFACE_FILE}: found no #[uniffi::export] free functions`,
        );
        return;
    }

    const wasmSet = new Set(wasmExports);
    const uniffiSet = new Set(uniffiExports);
    for (const name of wasmExports) {
        if (!uniffiSet.has(name)) {
            problems.push(
                `${UNIFFI_SURFACE_FILE}: missing #[uniffi::export] function ${name} declared in ${SURFACE_FUNCTION_FILE}`,
            );
        }
    }
    for (const name of uniffiExports) {
        if (!wasmSet.has(name)) {
            problems.push(
                `${SURFACE_FUNCTION_FILE}: missing SurfaceFunction variant for #[uniffi::export] function ${name} in ${UNIFFI_SURFACE_FILE}`,
            );
        }
    }
}

function pascalToSnake(name: string): string {
    return name
        .replaceAll(/([a-z0-9])([A-Z])/gu, "$1_$2")
        .replaceAll(/([A-Z]+)([A-Z][a-z])/gu, "$1_$2")
        .toLowerCase();
}

function extractEnumVariants(code: string, enumName: string): string[] | null {
    const header = new RegExp(
        String.raw`\bpub\s+enum\s+${enumName}\s*\{`,
        "u",
    ).exec(code);
    if (header === null) {
        return null;
    }
    const variants: string[] = [];
    let braceDepth = 1;
    let parenDepth = 0;
    let bracketDepth = 0;
    let expectingVariant = true;
    let index = header.index + header[0].length;
    while (index < code.length && braceDepth > 0) {
        const ch = code[index] ?? "";
        if (ch === "{" || ch === "}") {
            braceDepth += ch === "{" ? 1 : -1;
            index += 1;
            continue;
        }
        if (ch === "(" || ch === ")") {
            parenDepth += ch === "(" ? 1 : -1;
            index += 1;
            continue;
        }
        if (ch === "[" || ch === "]") {
            bracketDepth += ch === "[" ? 1 : -1;
            index += 1;
            continue;
        }
        const atEnumBody =
            braceDepth === 1 && parenDepth === 0 && bracketDepth === 0;
        if (atEnumBody && ch === ",") {
            expectingVariant = true;
            index += 1;
            continue;
        }
        if (atEnumBody && expectingVariant && /[A-Za-z_]/u.test(ch)) {
            const match = /^[A-Za-z_][A-Za-z0-9_]*/u.exec(code.slice(index));
            if (match !== null) {
                variants.push(match[0]);
                expectingVariant = false;
                index += match[0].length;
                continue;
            }
        }
        index += 1;
    }
    return variants;
}

function extractUniffiExportedFunctions(code: string): string[] {
    const exported: string[] = [];
    let braceDepth = 0;
    let hasUniffiExport = false;
    let index = 0;
    while (index < code.length) {
        const ch = code[index] ?? "";
        if (ch === "{" || ch === "}") {
            braceDepth += ch === "{" ? 1 : -1;
            if (braceDepth === 0) {
                hasUniffiExport = false;
            }
            index += 1;
            continue;
        }
        if (braceDepth > 0) {
            index += 1;
            continue;
        }
        if (ch === ";") {
            hasUniffiExport = false;
            index += 1;
            continue;
        }
        if (ch === "#" && code[index + 1] === "[") {
            const end = findMatchingBracket(code, index + 1);
            if (end === -1) {
                break;
            }
            const attr = code.slice(index + 2, end).trim();
            if (UNIFFI_EXPORT_ATTR.test(attr)) {
                hasUniffiExport = true;
            }
            index = end + 1;
            continue;
        }
        if (hasUniffiExport && /[a-z]/u.test(ch)) {
            const rest = code.slice(index);
            const fnMatch = PUB_FN_DECL.exec(rest);
            if (fnMatch !== null) {
                const name = fnMatch[1];
                if (name !== undefined) {
                    exported.push(name);
                }
                hasUniffiExport = false;
                index += fnMatch[0].length;
                continue;
            }
            const otherMatch = OTHER_ITEM_DECL.exec(rest);
            if (otherMatch !== null) {
                hasUniffiExport = false;
                index += otherMatch[0].length;
                continue;
            }
        }
        index += 1;
    }
    return exported;
}

function findMatchingBracket(code: string, openIndex: number): number {
    let depth = 0;
    for (let i = openIndex; i < code.length; i += 1) {
        const ch = code[i];
        if (ch === "[") {
            depth += 1;
        } else if (ch === "]") {
            depth -= 1;
            if (depth === 0) {
                return i;
            }
        }
    }
    return -1;
}

function stripRustCommentsAndStrings(source: string): string {
    let out = "";
    let i = 0;
    while (i < source.length) {
        const ch = source[i] ?? "";
        const next = source[i + 1] ?? "";
        if (ch === "/" && next === "/") {
            i += 2;
            while (i < source.length && source[i] !== "\n") {
                i += 1;
            }
            continue;
        }
        if (ch === "/" && next === "*") {
            let depth = 1;
            i += 2;
            while (i < source.length && depth > 0) {
                if (source[i] === "/" && source[i + 1] === "*") {
                    depth += 1;
                    i += 2;
                } else if (source[i] === "*" && source[i + 1] === "/") {
                    depth -= 1;
                    i += 2;
                } else {
                    i += 1;
                }
            }
            out += " ";
            continue;
        }
        if (ch === "r" && (next === '"' || next === "#")) {
            const rawEnd = skipRawString(source, i);
            if (rawEnd !== -1) {
                out += '""';
                i = rawEnd;
                continue;
            }
        }
        if (ch === '"') {
            i += 1;
            while (i < source.length && source[i] !== '"') {
                i += source[i] === "\\" ? 2 : 1;
            }
            i += 1;
            out += '""';
            continue;
        }
        if (ch === "'") {
            const charMatch = /^'(?:\\.|[^'\\])'/u.exec(source.slice(i));
            if (charMatch !== null) {
                out += "''";
                i += charMatch[0].length;
                continue;
            }
        }
        out += ch;
        i += 1;
    }
    return out;
}

function skipRawString(source: string, start: number): number {
    let hashes = 0;
    let i = start + 1;
    while (source[i] === "#") {
        hashes += 1;
        i += 1;
    }
    if (source[i] !== '"') {
        return -1;
    }
    i += 1;
    const closing = `"${"#".repeat(hashes)}`;
    const end = source.indexOf(closing, i);
    return end === -1 ? source.length : end + closing.length;
}
