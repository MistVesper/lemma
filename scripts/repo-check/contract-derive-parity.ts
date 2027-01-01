import type { TextEntry } from "./architecture-rules.ts";
import type { UniffiKind } from "./contract-derive-attributes.ts";
import {
    analyzeContractAttributes,
    hasTestCfg,
} from "./contract-derive-attributes.ts";
import {
    findMatchingBracket,
    skipRustLiteral,
    stripRustComments,
} from "./rust-source.ts";

/** Pure-crate types that intentionally derive `ts_rs::TS` without UniFFI. */
export const TS_ONLY_CONTRACTS: ReadonlySet<string> = new Set([
    "ClientFrame",
    "ServerFrame",
    "SurfaceFunction",
    "SurfaceFunctionResult",
]);

/** Pure-crate types that intentionally derive UniFFI without `ts_rs::TS`. */
export const UNIFFI_ONLY_CONTRACTS: ReadonlySet<string> = new Set();

const SELF_PATH = "scripts/repo-check/contract-derive-parity.ts";
const WORD_CHAR = /[A-Za-z0-9_]/u;
const WORD_START = /[A-Za-z_]/u;
const WORD_TOKEN = /^[A-Za-z_][A-Za-z0-9_]*/u;
const PUB_TYPE_DECL = /^pub\s+(struct|enum)\s+([A-Za-z_][A-Za-z0-9_]*)\b/u;

type TypeKind = "struct" | "enum";

interface ParsedType {
    path: string;
    line: number;
    kind: TypeKind;
    name: string;
    attrs: string[];
}

interface SeenContract {
    ts: boolean;
    uniffi: boolean;
}

/**
 * Checks that public contract structs and enums in `PURE_CRATES` pair
 * `ts_rs::TS` with the matching `uniffi::Record` or `uniffi::Enum` derive
 * behind their respective feature gates, and that the single-side allowlists
 * remain fresh.
 */
export function checkContractDeriveParity(
    sources: readonly TextEntry[],
    problems: string[],
): void {
    const seen = new Map<string, SeenContract>();

    for (const source of sources) {
        for (const item of extractTopLevelTypes(source.path, source.text)) {
            checkType(item, seen, problems);
        }
    }

    if (seen.size === 0) {
        problems.push(
            `${SELF_PATH}: found no ts-rs or UniFFI contract types in PURE_CRATES`,
        );
        return;
    }

    checkAllowlistFreshness(
        "TS_ONLY_CONTRACTS",
        TS_ONLY_CONTRACTS,
        seen,
        "ts",
        problems,
    );
    checkAllowlistFreshness(
        "UNIFFI_ONLY_CONTRACTS",
        UNIFFI_ONLY_CONTRACTS,
        seen,
        "uniffi",
        problems,
    );
}

function checkType(
    item: ParsedType,
    seen: Map<string, SeenContract>,
    problems: string[],
): void {
    const info = analyzeContractAttributes(item.attrs);
    const location = `${item.path}:${item.line}: pub ${item.kind} ${item.name}`;

    for (const traitName of info.misgated) {
        const feature = traitName === "ts_rs::TS" ? "ts" : "uniffi";
        problems.push(
            `${location} must gate ${traitName} behind #[cfg_attr(feature = "${feature}", derive(${traitName}))]`,
        );
    }

    const hasUniffi = info.uniffiKinds.size > 0;
    if (!info.ts && !hasUniffi) {
        return;
    }

    const previous = seen.get(item.name);
    seen.set(item.name, {
        ts: (previous?.ts ?? false) || info.ts,
        uniffi: (previous?.uniffi ?? false) || hasUniffi,
    });

    const expectedUniffi: UniffiKind =
        item.kind === "struct" ? "Record" : "Enum";
    const wrongUniffi: UniffiKind = item.kind === "struct" ? "Enum" : "Record";

    if (info.uniffiKinds.has(wrongUniffi)) {
        problems.push(
            `${location} derives uniffi::${wrongUniffi} instead of uniffi::${expectedUniffi}`,
        );
    }

    if (info.ts && !hasUniffi && !TS_ONLY_CONTRACTS.has(item.name)) {
        problems.push(
            `${location} derives ts_rs::TS without uniffi::${expectedUniffi}`,
        );
    }

    if (hasUniffi && !info.ts && !UNIFFI_ONLY_CONTRACTS.has(item.name)) {
        const uniffiList = [...info.uniffiKinds]
            .map((kind) => `uniffi::${kind}`)
            .join(", ");
        problems.push(`${location} derives ${uniffiList} without ts_rs::TS`);
    }
}

function checkAllowlistFreshness(
    listName: string,
    allowlist: ReadonlySet<string>,
    seen: ReadonlyMap<string, SeenContract>,
    expectedSide: "ts" | "uniffi",
    problems: string[],
): void {
    for (const name of allowlist) {
        const entry = seen.get(name);
        if (entry === undefined) {
            problems.push(
                `${SELF_PATH}: ${listName} lists ${name}, which was not found with a contract derive`,
            );
            continue;
        }
        const matches =
            expectedSide === "ts"
                ? entry.ts && !entry.uniffi
                : entry.uniffi && !entry.ts;
        if (!matches) {
            problems.push(
                `${SELF_PATH}: ${listName} lists ${name}, which no longer derives only ${expectedSide}`,
            );
        }
    }
}

function extractTopLevelTypes(path: string, text: string): ParsedType[] {
    const code = stripRustComments(text);
    const items: ParsedType[] = [];
    let braceDepth = 0;
    let attrs: string[] = [];
    let i = 0;

    while (i < code.length) {
        const literalEnd = skipRustLiteral(code, i);
        if (literalEnd !== -1) {
            i = literalEnd;
            continue;
        }

        const ch = code[i] ?? "";
        if (ch === "{") {
            braceDepth += 1;
            i += 1;
            continue;
        }
        if (ch === "}") {
            braceDepth = Math.max(0, braceDepth - 1);
            if (braceDepth === 0) {
                attrs = [];
            }
            i += 1;
            continue;
        }
        if (braceDepth > 0) {
            i += 1;
            continue;
        }
        if (ch === ";") {
            attrs = [];
            i += 1;
            continue;
        }
        if (ch === "#" && code[i + 1] === "!" && code[i + 2] === "[") {
            const end = findMatchingBracket(code, i + 2);
            if (end === -1) {
                break;
            }
            i = end + 1;
            continue;
        }
        if (ch === "#" && code[i + 1] === "[") {
            const end = findMatchingBracket(code, i + 1);
            if (end === -1) {
                break;
            }
            attrs.push(code.slice(i + 2, end).trim());
            i = end + 1;
            continue;
        }
        const prev = i > 0 ? (code[i - 1] ?? "") : "";
        if (WORD_START.test(ch) && (prev === "" || !WORD_CHAR.test(prev))) {
            const rest = code.slice(i);
            if (hasTestCfg(attrs)) {
                attrs = [];
            } else {
                const typeMatch = PUB_TYPE_DECL.exec(rest);
                if (typeMatch !== null) {
                    const kind: TypeKind =
                        typeMatch[1] === "struct" ? "struct" : "enum";
                    const name = typeMatch[2] ?? "";
                    const keywordIndex = i + typeMatch[0].indexOf(kind);
                    items.push({
                        path,
                        line: lineNumberAt(code, keywordIndex),
                        kind,
                        name,
                        attrs,
                    });
                    attrs = [];
                    i += typeMatch[0].length;
                    continue;
                }
            }
            const word = WORD_TOKEN.exec(rest);
            attrs = [];
            i += word === null ? 1 : word[0].length;
            continue;
        }
        i += 1;
    }

    return items;
}

function lineNumberAt(code: string, index: number): number {
    let line = 1;
    for (let i = 0; i < index; i += 1) {
        if (code[i] === "\n") {
            line += 1;
        }
    }
    return line;
}
