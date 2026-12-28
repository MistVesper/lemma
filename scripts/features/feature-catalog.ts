import { isDeepStrictEqual } from "node:util";
import { parse } from "yaml";

import { readText } from "../shared/repository.ts";
import { isRecord } from "../shared/type-guards.ts";
import { FEATURE_GROUPS, groupOf } from "./feature-group.ts";
import type { FeatureGroupId } from "./feature-group.ts";

const FEATURES_YAML = "docs/features/features.yaml";
export const CLIENTS = ["web", "desktop", "android"] as const;

const FEATURE_ID =
    /^[a-z][a-z0-9]*(?:-[a-z0-9]+)*\.[a-z][a-z0-9]*(?:-[a-z0-9]+)*$/u;
const FEATURE_USE =
    /^(?:(?:wire|surface)\.[A-Z][A-Za-z0-9]*|tool\.[a-z][a-z0-9_]*)$/u;
const ENTRY_KEYS = new Set(["title", "zh", "uses", ...CLIENTS]);

export type Client = (typeof CLIENTS)[number];

export type FeatureStatus =
    | { kind: "yes" }
    | { kind: "gap"; issue: number }
    | { kind: "na"; reason: string };

export interface Feature {
    id: string;
    group: FeatureGroupId;
    title: string;
    zh: string;
    uses: string[];
    status: Record<Client, FeatureStatus>;
}

export function readCatalog(): Feature[] {
    const text = readText(FEATURES_YAML);
    if (text === null) {
        throw new Error(`${FEATURES_YAML} is missing`);
    }
    return parseCatalog(text);
}

/** Throws an error listing every schema violation in the catalog. */
export function parseCatalog(text: string): Feature[] {
    const raw: unknown = parse(text);
    if (!isRecord(raw)) {
        throw new TypeError(`${FEATURES_YAML}: root must be a YAML mapping`);
    }
    const problems: string[] = [];
    const features = Object.entries(raw).flatMap(
        ([id, entry]) => parseFeature(id, entry, problems) ?? [],
    );
    checkGroupOrder(features, problems);
    if (problems.length > 0) {
        throw new Error(
            `Invalid ${FEATURES_YAML}:\n  ${problems.join("\n  ")}`,
        );
    }
    return features;
}

function parseFeature(
    id: string,
    entry: unknown,
    problems: string[],
): Feature | null {
    const group = groupOf(id);
    if (!FEATURE_ID.test(id)) {
        problems.push(`${id}: id must be <domain>.<name> in kebab-case`);
    } else if (group === undefined) {
        problems.push(
            `${id}: domain must be one of ${FEATURE_GROUPS.flatMap(({ domains }) => domains).join(", ")}`,
        );
    }
    if (!isRecord(entry)) {
        problems.push(`${id}: entry must be a mapping`);
        return null;
    }
    for (const key of Object.keys(entry)) {
        if (!ENTRY_KEYS.has(key)) {
            problems.push(`${id}: unknown key ${key}`);
        }
    }
    const title = parseText(`${id}: title`, entry["title"], problems);
    const zh = parseText(`${id}: zh`, entry["zh"], problems);
    const uses = parseUses(id, entry["uses"], problems);
    const web = parseStatus(`${id}: web`, entry["web"], problems);
    const android = parseStatus(`${id}: android`, entry["android"], problems);
    const desktop =
        "desktop" in entry
            ? parseStatus(`${id}: desktop`, entry["desktop"], problems)
            : web;
    if (
        "desktop" in entry &&
        desktop !== null &&
        isDeepStrictEqual(desktop, web)
    ) {
        problems.push(`${id}: desktop repeats web; remove it`);
    }
    if (
        group === undefined ||
        title === null ||
        zh === null ||
        web === null ||
        desktop === null ||
        android === null
    ) {
        return null;
    }
    return { id, group, title, zh, uses, status: { web, desktop, android } };
}

function parseText(
    where: string,
    raw: unknown,
    problems: string[],
): string | null {
    if (typeof raw !== "string" || raw.trim() === "") {
        problems.push(`${where} must be a non-empty string`);
        return null;
    }
    return raw;
}

function parseUses(id: string, raw: unknown, problems: string[]): string[] {
    if (raw === undefined) {
        return [];
    }
    if (!Array.isArray(raw)) {
        problems.push(`${id}: uses must be a list`);
        return [];
    }
    const uses: string[] = [];
    for (const item of raw as unknown[]) {
        if (typeof item !== "string" || !FEATURE_USE.test(item)) {
            problems.push(
                `${id}: uses item ${JSON.stringify(item)} must be wire.<Variant>, surface.<Variant>, or tool.<name>`,
            );
        } else if (uses.includes(item)) {
            problems.push(`${id}: uses lists ${item} twice`);
        } else {
            uses.push(item);
        }
    }
    return uses;
}

function parseStatus(
    where: string,
    raw: unknown,
    problems: string[],
): FeatureStatus | null {
    if (raw === "yes") {
        return { kind: "yes" };
    }
    if (isRecord(raw) && Object.keys(raw).length === 1) {
        const { gap, na } = raw;
        if (typeof gap === "number" && Number.isSafeInteger(gap) && gap > 0) {
            return { kind: "gap", issue: gap };
        }
        if (typeof na === "string" && na.trim() !== "") {
            return { kind: "na", reason: na };
        }
    }
    problems.push(
        `${where} must be yes, { gap: <issue number> }, or { na: <reason> }`,
    );
    return null;
}

function checkGroupOrder(
    features: readonly Feature[],
    problems: string[],
): void {
    const order = FEATURE_GROUPS.map(({ id }) => id);
    for (const [index, { id, group }] of features.entries()) {
        const previous = features[index - 1];
        if (
            previous !== undefined &&
            order.indexOf(group) < order.indexOf(previous.group)
        ) {
            problems.push(
                `${id}: the ${group} group must precede the ${previous.group} group`,
            );
        }
    }
}
