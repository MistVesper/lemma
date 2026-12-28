import { isRecord } from "../shared/type-guards.ts";
import type { CrateDependency, CrateManifest } from "./crate-manifest.ts";
import {
    featuresOf,
    manifestDependencies,
    manifestName,
} from "./crate-manifest.ts";

/**
 * The workspace crates each crate depends on. Normal dependencies match these
 * exactly; dev and build dependencies stay within them.
 */
export const CRATE_DAG: Readonly<Record<string, readonly string[]>> = {
    "lemma-core": [],
    "lemma-surface": ["lemma-core"],
    "lemma-fs": [],
    "lemma-http": ["lemma-core"],
    "lemma-ai": ["lemma-core", "lemma-http"],
    "lemma-provider": ["lemma-ai", "lemma-core", "lemma-fs", "lemma-http"],
    "lemma-session": ["lemma-core", "lemma-fs"],
    "lemma-workspace": ["lemma-core", "lemma-fs"],
    "lemma-tool": ["lemma-core", "lemma-http", "lemma-workspace"],
    "lemma-engine": [
        "lemma-ai",
        "lemma-core",
        "lemma-fs",
        "lemma-http",
        "lemma-provider",
        "lemma-session",
        "lemma-tool",
        "lemma-workspace",
    ],
    "lemma-daemon": ["lemma-engine"],
    "lemma-napi": ["lemma-engine"],
    "lemma-uniffi": ["lemma-core", "lemma-engine", "lemma-surface"],
};

/**
 * External crates that only the listed workspace crates depend on, in any
 * section.
 */
const EXTERNAL_OWNERS: Readonly<Record<string, readonly string[]>> = {
    libc: ["lemma-workspace"],
    reqwest: ["lemma-http"],
    rusqlite: ["lemma-provider"],
    scraper: ["lemma-tool"],
    "windows-sys": ["lemma-workspace"],
};

/** Crates without I/O that also compile to WebAssembly. */
const PURE_CRATES: readonly string[] = ["lemma-core", "lemma-surface"];
const PURE_DEPENDENCIES: readonly string[] = [
    "chrono",
    "serde",
    "serde_json",
    "thiserror",
    "ts-rs",
    "uniffi",
];
const IMPURE_DEPENDENCIES: ReadonlySet<string> = new Set([
    "futures",
    "reqwest",
    "tokio",
]);

const FLAT_CRATE_MANIFEST = /^crates\/lemma-[^/]+\/Cargo\.toml$/u;
const WEB_UI_SOURCE = /^web\/src\/ui\//u;
const NPM_RANGE = /^\^\d+\.\d+\.\d+(?:-[0-9A-Za-z.-]+)?$/u;
const CARGO_EXACT_SEGMENTS = /^\d+\.\d+(?:\.\d+)?(?:-[0-9A-Za-z.-]+)?$/u;
const ANDROID_FEATURE =
    /^android-native\/src\/main\/kotlin\/.+\/ui\/([^/]+)\//u;
const ANDROID_UI_IMPORT =
    /^import\s+io\.github\.mistvesper\.lemma\.ui\.([a-z0-9_]+)\b/gmu;

export interface PathRule {
    readonly name: string;
    readonly pattern: RegExp;
}

export const ARCHITECTURE_PATH_RULES: readonly PathRule[] = [
    { name: "FLAT_CRATE_MANIFEST", pattern: FLAT_CRATE_MANIFEST },
    { name: "WEB_UI_SOURCE", pattern: WEB_UI_SOURCE },
    { name: "ANDROID_FEATURE", pattern: ANDROID_FEATURE },
];

export function checkPathRuleCoverage(
    paths: readonly string[],
    rules: readonly PathRule[],
    problems: string[],
): void {
    for (const { name, pattern } of rules) {
        if (!paths.some((file) => pattern.test(file))) {
            problems.push(
                `repo-check: path rule ${name} (${String(pattern)}) matched 0 repository files`,
            );
        }
    }
}

export interface TextEntry {
    path: string;
    text: string;
}

/**
 * Checks that `dag` names exactly the crates of the workspace and has a
 * topological order.
 */
export function checkCrateDag(
    dag: Readonly<Record<string, readonly string[]>>,
    manifests: readonly CrateManifest[],
    problems: string[],
): void {
    const names = new Set(manifests.map(({ text }) => manifestName(text)));
    for (const [name, deps] of Object.entries(dag)) {
        if (!names.has(name)) {
            problems.push(`CRATE_DAG: ${name} has no manifest under crates/`);
        }
        for (const dep of deps) {
            if (dag[dep] === undefined) {
                problems.push(`CRATE_DAG: ${name} lists unknown crate ${dep}`);
            }
        }
    }
    const pending = new Map(Object.entries(dag));
    for (;;) {
        const ready = [...pending.keys()].filter((name) =>
            (pending.get(name) ?? []).every((dep) => !pending.has(dep)),
        );
        if (ready.length === 0) {
            break;
        }
        for (const name of ready) {
            pending.delete(name);
        }
    }
    if (pending.size > 0) {
        const cyclic = [...pending.keys()].toSorted().join(", ");
        problems.push(`CRATE_DAG: dependency cycle among or below ${cyclic}`);
    }
}

export function checkCrateArchitecture(
    workspaceCargoToml: string,
    manifests: readonly CrateManifest[],
    problems: string[],
): void {
    checkWorkspaceCargoVersions(workspaceCargoToml, problems);
    for (const manifest of manifests) {
        const report = (problem: string) => {
            problems.push(`${manifest.path}: ${problem}`);
        };
        if (!FLAT_CRATE_MANIFEST.test(manifest.path)) {
            report("crates must sit flat under crates/lemma-<name>/Cargo.toml");
        }
        const name = manifestName(manifest.text);
        if (name === undefined) {
            report("missing package name");
            continue;
        }
        if (!name.startsWith("lemma-")) {
            report(`crate name ${name} must start with lemma-`);
        }
        if (!/\[lints\]\s*workspace\s*=\s*true/u.test(manifest.text)) {
            report("crate must opt into [lints] workspace = true");
        }
        const deps = manifestDependencies(manifest.text);
        checkWorkspaceDependencies(name, deps, report);
        checkExternalOwners(name, deps, report);
        if (PURE_CRATES.includes(name)) {
            checkPurity(name, deps, workspaceCargoToml, report);
        }
    }
}

function checkWorkspaceDependencies(
    name: string,
    deps: readonly CrateDependency[],
    report: (problem: string) => void,
): void {
    const allowed = CRATE_DAG[name];
    if (allowed === undefined) {
        report(`crate ${name} is missing from CRATE_DAG`);
        return;
    }
    const internal = deps.filter((dep) => dep.name.startsWith("lemma-"));
    for (const dep of internal) {
        if (!allowed.includes(dep.name)) {
            report(
                `${name} cannot have ${dep.name} as a ${dep.kind} dependency; CRATE_DAG allows ${allowed.length === 0 ? "none" : allowed.join(", ")}`,
            );
        }
    }
    const normal = new Set(
        internal.filter((dep) => dep.kind === "normal").map((dep) => dep.name),
    );
    for (const missing of allowed.filter((dep) => !normal.has(dep))) {
        report(
            `CRATE_DAG lists ${missing} for ${name}, which is no normal dependency of it`,
        );
    }
}

function checkExternalOwners(
    name: string,
    deps: readonly CrateDependency[],
    report: (problem: string) => void,
): void {
    for (const dep of new Set(deps.map((entry) => entry.name))) {
        const owners = EXTERNAL_OWNERS[dep];
        if (owners !== undefined && !owners.includes(name)) {
            report(
                `${name} cannot depend on ${dep}, which belongs to ${owners.join(", ")}`,
            );
        }
    }
}

function checkPurity(
    name: string,
    deps: readonly CrateDependency[],
    workspaceCargoToml: string,
    report: (problem: string) => void,
): void {
    const pure = new Set([...PURE_CRATES, ...PURE_DEPENDENCIES]);
    for (const dep of deps) {
        const isImpure =
            dep.kind === "normal"
                ? !pure.has(dep.name)
                : IMPURE_DEPENDENCIES.has(dep.name);
        if (isImpure) {
            report(
                `pure crate ${name} cannot have ${dep.name} as a ${dep.kind} dependency`,
            );
        }
        if (
            dep.name === "chrono" &&
            (dep.features.includes("clock") ||
                workspaceEnablesClock(workspaceCargoToml))
        ) {
            report(`pure crate ${name} must use chrono without clock`);
        }
    }
}

/**
 * Whether the workspace entry of chrono turns on `clock`, which is one of its
 * default features.
 */
function workspaceEnablesClock(workspaceCargoToml: string): boolean {
    const entry = /^chrono\s*=.*$/mu.exec(workspaceCargoToml)?.[0];
    return (
        entry !== undefined &&
        (!/\bdefault-features\s*=\s*false/u.test(entry) ||
            featuresOf(entry).includes("clock"))
    );
}

export function checkNpmDependencyRanges(
    manifests: readonly TextEntry[],
    problems: string[],
): void {
    for (const { path, text } of manifests) {
        const parsed: unknown = JSON.parse(text);
        if (!isRecord(parsed)) {
            continue;
        }
        for (const key of ["dependencies", "devDependencies"]) {
            const section = parsed[key];
            if (!isRecord(section)) {
                continue;
            }
            for (const [dep, range] of Object.entries(section)) {
                if (typeof range !== "string" || !NPM_RANGE.test(range)) {
                    problems.push(
                        `${path}: ${dep} version "${String(range)}" must use full ^x.y.z compatible range`,
                    );
                }
            }
        }
    }
}

export function checkAndroidBoundaries(
    kotlinFiles: readonly TextEntry[],
    problems: string[],
): void {
    for (const { path, text } of kotlinFiles) {
        const feature = ANDROID_FEATURE.exec(path)?.[1];
        if (feature === undefined || feature === "components") {
            continue;
        }
        for (const match of text.matchAll(ANDROID_UI_IMPORT)) {
            const target = match[1];
            if (
                target !== undefined &&
                target !== feature &&
                target !== "components" &&
                !(feature === "session" && target === "agent")
            ) {
                problems.push(
                    `${path}: ui/${feature} cannot import sibling feature ui/${target}`,
                );
            }
        }
    }
}

/**
 * Every crate that depends on each workspace crate, directly or through others,
 * sorted.
 */
export function crateDependents(
    manifests: readonly CrateManifest[],
): Readonly<Record<string, readonly string[]>> {
    const direct = new Map<string, Set<string>>();
    for (const { text } of manifests) {
        const name = manifestName(text);
        if (name === undefined) {
            continue;
        }
        for (const dep of manifestDependencies(text)) {
            if (dep.name.startsWith("lemma-") && dep.name !== name) {
                const users = direct.get(dep.name) ?? new Set<string>();
                direct.set(dep.name, users.add(name));
            }
        }
    }
    return Object.fromEntries(
        [...direct.keys()].map((dep) => [dep, reachable(dep, direct)]),
    );
}

function reachable(
    start: string,
    edges: ReadonlyMap<string, ReadonlySet<string>>,
): string[] {
    const found = new Set<string>([start]);
    for (const name of found) {
        for (const next of edges.get(name) ?? []) {
            found.add(next);
        }
    }
    found.delete(start);
    return [...found].toSorted();
}

function checkWorkspaceCargoVersions(
    workspaceCargoToml: string,
    problems: string[],
): void {
    const section =
        workspaceCargoToml
            .split(/^\[workspace\.dependencies\]\s*$/mu)[1]
            ?.split(/^\[/mu)[0] ?? "";
    for (const match of section.matchAll(
        /^([a-z0-9_-]+)\s*=\s*(?:"([^"]+)"|\{[^}]*version\s*=\s*"([^"]+)")/gmu,
    )) {
        const dep = match[1] ?? "";
        const version = match[2] ?? match[3] ?? "";
        if (!CARGO_EXACT_SEGMENTS.test(version)) {
            problems.push(
                `Cargo.toml: ${dep} version "${version}" must write bare release components without range operators`,
            );
        }
    }
}
