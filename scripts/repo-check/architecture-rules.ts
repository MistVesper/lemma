import { isRecord } from "../shared/type-guards.ts";

const CRATE_LAYERS: Readonly<Record<string, number>> = {
    "lemma-proto": 0,
    "lemma-core": 0,
    "lemma-store": 1,
    "lemma-exec": 2,
    "lemma-engine": 3,
    "lemma-daemon": 4,
    "lemma-napi": 4,
    "lemma-uniffi": 4,
};

const FLAT_CRATE_MANIFEST = /^crates\/lemma-[^/]+\/Cargo\.toml$/u;
const PROTO_BUILD_SCRIPT = /^crates\/lemma-proto\/build\.rs$/u;
export const PROTO_SOURCE = /^proto\/lemma\/v1\/[^/]+\.proto$/u;
const DEPENDENCY_SECTION =
    /^\[(?:target\..+\.)?(?:dev-|build-)?dependencies\]$/u;
const WEB_UI_SOURCE = /^web\/src\/ui\//u;
const NPM_RANGE = /^\^\d+\.\d+\.\d+(?:-[0-9A-Za-z.-]+)?$/u;
const CARGO_EXACT_SEGMENTS = /^\d+\.\d+(?:\.\d+)?(?:-[0-9A-Za-z.-]+)?$/u;
const MOBILE_FEATURE =
    /^mobile\/shared\/src\/androidMain\/kotlin\/.+\/ui\/([^/]+)\//u;
const MOBILE_UI_IMPORT =
    /^import\s+io\.github\.mistvesper\.lemma\.ui\.([a-z0-9_]+)\b/gmu;
const COMMON_KOTLIN_SOURCE =
    /^mobile\/shared\/src\/common(?:Main|Test)\/kotlin\//u;

export interface PathRule {
    readonly name: string;
    readonly pattern: RegExp;
}

export const ARCHITECTURE_PATH_RULES: readonly PathRule[] = [
    { name: "FLAT_CRATE_MANIFEST", pattern: FLAT_CRATE_MANIFEST },
    { name: "PROTO_BUILD_SCRIPT", pattern: PROTO_BUILD_SCRIPT },
    { name: "PROTO_SOURCE", pattern: PROTO_SOURCE },
    { name: "WEB_UI_SOURCE", pattern: WEB_UI_SOURCE },
    { name: "MOBILE_FEATURE", pattern: MOBILE_FEATURE },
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

export interface CrateManifest {
    path: string;
    text: string;
}

export interface TextEntry {
    path: string;
    text: string;
}

export function checkCrateArchitecture(
    workspaceCargoToml: string,
    manifests: readonly CrateManifest[],
    problems: string[],
): void {
    checkWorkspaceCargoVersions(workspaceCargoToml, problems);
    for (const manifest of manifests) {
        if (!FLAT_CRATE_MANIFEST.test(manifest.path)) {
            problems.push(
                `${manifest.path}: crates must sit flat under crates/lemma-<name>/Cargo.toml`,
            );
        }
        const name = manifestName(manifest.text);
        if (name === undefined) {
            problems.push(`${manifest.path}: missing package name`);
            continue;
        }
        if (!name.startsWith("lemma-")) {
            problems.push(
                `${manifest.path}: crate name ${name} must start with lemma-`,
            );
        }
        if (!/\[lints\]\s*workspace\s*=\s*true/u.test(manifest.text)) {
            problems.push(
                `${manifest.path}: crate must opt into [lints] workspace = true`,
            );
        }
        const ownLayer = CRATE_LAYERS[name];
        if (ownLayer === undefined) {
            problems.push(
                `${manifest.path}: crate ${name} is unassigned in CRATE_LAYERS`,
            );
            continue;
        }
        const deps = manifestDependencies(manifest.text);
        for (const dep of deps) {
            const depLayer = CRATE_LAYERS[dep];
            if (depLayer === undefined) {
                continue;
            }
            if (depLayer > ownLayer) {
                problems.push(
                    `${manifest.path}: ${name} (layer ${ownLayer}) cannot depend on higher-layer ${dep} (layer ${depLayer})`,
                );
            }
            if (ownLayer < 4 && depLayer === 4) {
                problems.push(
                    `${manifest.path}: shared crate ${name} cannot depend on host crate ${dep}`,
                );
            }
            if (ownLayer === 4 && depLayer === 4 && dep !== name) {
                problems.push(
                    `${manifest.path}: host crate ${name} cannot depend on sibling host crate ${dep}`,
                );
            }
        }
    }
}

export function checkProtoBuildList(
    protoFiles: readonly string[],
    buildRsPath: string,
    buildRsText: string,
    problems: string[],
): void {
    const listed = new Set(
        [
            ...buildRsText.matchAll(
                /"(?:\.\.\/)+proto\/(lemma\/v1\/[^"]+\.proto)"/gu,
            ),
        ].map((m) => `proto/${m[1]}`),
    );
    if (listed.size === 0) {
        problems.push(`${buildRsPath}: lists no proto files`);
    }
    for (const file of protoFiles) {
        if (!listed.has(file)) {
            problems.push(
                `${buildRsPath}: missing ${file} in the proto file list`,
            );
        }
    }
    for (const entry of listed) {
        if (!protoFiles.includes(entry)) {
            problems.push(`${buildRsPath}: stale proto entry ${entry}`);
        }
    }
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

export function checkMobileBoundaries(
    kotlinFiles: readonly TextEntry[],
    problems: string[],
): void {
    for (const { path, text } of kotlinFiles) {
        if (COMMON_KOTLIN_SOURCE.test(path)) {
            problems.push(
                `${path}: Kotlin sources belong in androidMain or androidHostTest`,
            );
        }
        const feature = MOBILE_FEATURE.exec(path)?.[1];
        if (feature === undefined || feature === "components") {
            continue;
        }
        for (const match of text.matchAll(MOBILE_UI_IMPORT)) {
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

export function crateDependents(
    manifests: readonly CrateManifest[],
): Readonly<Record<string, readonly string[]>> {
    const dependents = new Map<string, Set<string>>();
    for (const manifest of manifests) {
        const name = manifestName(manifest.text);
        if (name === undefined || !name.startsWith("lemma-")) {
            continue;
        }
        for (const dep of manifestDependencies(manifest.text)) {
            if (!dep.startsWith("lemma-") || dep === name) {
                continue;
            }
            const users = dependents.get(dep) ?? new Set<string>();
            users.add(name);
            dependents.set(dep, users);
        }
    }
    return Object.fromEntries(
        [...dependents.entries()].map(([dep, users]) => [
            dep,
            [...users].toSorted(),
        ]),
    );
}

function manifestName(cargoToml: string): string | undefined {
    return /^\s*name\s*=\s*"([^"]+)"/mu.exec(cargoToml)?.[1];
}

function manifestDependencies(cargoToml: string): string[] {
    const deps = new Set<string>();
    let inDependencies = false;
    for (const line of cargoToml.split(/\r?\n/u)) {
        if (line.startsWith("[")) {
            inDependencies = DEPENDENCY_SECTION.test(line.trim());
            continue;
        }
        const name = inDependencies
            ? /^([a-z0-9_-]+)\s*[.=]/u.exec(line)?.[1]
            : undefined;
        if (name !== undefined) {
            deps.add(name);
        }
    }
    return [...deps];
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
