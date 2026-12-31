import { findMatchingParen, splitTopLevelArgs } from "./rust-source.ts";

const IDENT_PATH = /^[A-Za-z_][A-Za-z0-9_:]*/u;

export type UniffiKind = "Record" | "Enum";

type FeatureGate = "ts" | "uniffi" | "other" | "none";

interface ContractDeriveInfo {
    ts: boolean;
    uniffiKinds: Set<UniffiKind>;
    misgated: Set<string>;
}

/**
 * Parses outer attributes of a Rust item to find properly gated and misgated
 * `ts_rs::TS`, `uniffi::Record`, and `uniffi::Enum` derives.
 */
export function analyzeContractAttributes(
    attrs: readonly string[],
): ContractDeriveInfo {
    const info: ContractDeriveInfo = {
        ts: false,
        uniffiKinds: new Set(),
        misgated: new Set(),
    };
    for (const attr of attrs) {
        inspectMetaItem(attr.trim(), "none", info);
    }
    return info;
}

/**
 * Reports whether an item's outer attributes gate it behind `#[cfg(test)]` or
 * `#[cfg(all(test, ...))]`.
 */
export function hasTestCfg(attrs: readonly string[]): boolean {
    for (const attr of attrs) {
        const call = parseMetaCall(attr.trim());
        if (call?.name !== "cfg") {
            continue;
        }
        const inner = call.inner.trim();
        if (inner === "test") {
            return true;
        }
        const nested = parseMetaCall(inner);
        if (
            nested?.name === "all" &&
            splitTopLevelArgs(nested.inner).some((arg) => arg.trim() === "test")
        ) {
            return true;
        }
    }
    return false;
}

function inspectMetaItem(
    meta: string,
    gate: FeatureGate,
    info: ContractDeriveInfo,
): void {
    const call = parseMetaCall(meta);
    if (call === null) {
        recordContractTrait(meta, "none", info);
        return;
    }
    if (call.name === "cfg_attr") {
        const args = splitTopLevelArgs(call.inner);
        if (args.length < 2) {
            return;
        }
        const nextGate: FeatureGate =
            gate === "none" ? parseFeatureGate(args[0] ?? "") : "other";
        for (const item of args.slice(1)) {
            inspectMetaItem(item, nextGate, info);
        }
        return;
    }
    if (call.name === "derive") {
        for (const traitName of splitTopLevelArgs(call.inner)) {
            recordContractTrait(traitName, gate, info);
        }
    }
}

function recordContractTrait(
    rawTrait: string,
    gate: FeatureGate,
    info: ContractDeriveInfo,
): void {
    const traitName = rawTrait.replaceAll(/\s+/gu, "");
    if (traitName === "ts_rs::TS") {
        if (gate === "ts") {
            info.ts = true;
        } else {
            info.misgated.add(traitName);
        }
        return;
    }
    if (traitName === "uniffi::Record" || traitName === "uniffi::Enum") {
        if (gate === "uniffi") {
            info.uniffiKinds.add(
                traitName === "uniffi::Record" ? "Record" : "Enum",
            );
        } else {
            info.misgated.add(traitName);
        }
    }
}

function parseFeatureGate(condition: string): FeatureGate {
    const compact = condition.replaceAll(/\s+/gu, "");
    if (compact === 'feature="ts"') {
        return "ts";
    }
    if (compact === 'feature="uniffi"') {
        return "uniffi";
    }
    return "other";
}

function parseMetaCall(meta: string): { name: string; inner: string } | null {
    const open = meta.indexOf("(");
    if (open === -1) {
        return null;
    }
    const name = meta.slice(0, open).trim();
    const nameMatch = IDENT_PATH.exec(name);
    if (nameMatch === null || nameMatch[0] !== name) {
        return null;
    }
    const close = findMatchingParen(meta, open);
    if (close === -1 || meta.slice(close + 1).trim() !== "") {
        return null;
    }
    return { name, inner: meta.slice(open + 1, close) };
}
