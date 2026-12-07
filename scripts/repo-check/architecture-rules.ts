import { isRecord } from "../shared/type-guards.ts";

const CRATE_LAYERS: Readonly<Record<string, number>> = {
    "lemma-proto": 0,
    "lemma-core": 0,
    "lemma-model": 0,
    "lemma-db": 1,
    "lemma-session": 1,
    "lemma-provider": 1,
    "lemma-crypto": 1,
    "lemma-adapter": 2,
    "lemma-tool": 2,
    "lemma-agent": 3,
    "lemma-rpc": 4,
    "lemma-engine": 5,
    "lemma-daemon": 6,
    "lemma-napi": 6,
    "lemma-uniffi": 6,
};

const NPM_RANGE = /^\^\d+\.\d+\.\d+(?:-[0-9A-Za-z.-]+)?$/u;
const CARGO_EXACT_SEGMENTS = /^\d+\.\d+(?:\.\d+)?(?:-[0-9A-Za-z.-]+)?$/u;
const SESSION_SQL = /\b(?:FROM|INTO|UPDATE)\s+(?:sessions|messages)\b/u;
const PROVIDER_SQL = /\b(?:FROM|INTO|UPDATE)\s+(?:providers|web_providers)\b/u;
const MULTI_COLUMN_SQL = /"((?:SELECT|INSERT\s+INTO)\s+[^"]{45,})"/gsu;
const MOBILE_FEATURE =
    /^mobile\/shared\/src\/(?:commonMain|androidMain)\/kotlin\/.+\/ui\/([^/]+)\//u;
const MOBILE_UI_IMPORT =
    /^import\s+io\.github\.mistvesper\.lemma\.ui\.([a-z0-9_]+)\b/gmu;
const COMMON_JVM_IMPORT = /^import\s+(?:java\.|okhttp3\.|com\.connectrpc\.)/mu;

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
        const name = /^\s*name\s*=\s*"([^"]+)"/mu.exec(manifest.text)?.[1];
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
        const deps = productionDependencies(manifest.text);
        if (
            (ownLayer === 2 || ownLayer === 3) &&
            (deps.includes("lemma-db") || deps.includes("sqlx"))
        ) {
            problems.push(
                `${manifest.path}: execution and agent crates access persistence only through lemma-session and lemma-provider`,
            );
        }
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
            if (manifest.path.startsWith("crates/shared/") && depLayer === 6) {
                problems.push(
                    `${manifest.path}: shared crate ${name} cannot depend on host crate ${dep}`,
                );
            }
            if (ownLayer === 6 && depLayer === 6 && dep !== name) {
                problems.push(
                    `${manifest.path}: host crate ${name} cannot depend on sibling host crate ${dep}`,
                );
            }
        }
    }
}

export function checkSqlOwnership(
    rustFiles: readonly TextEntry[],
    problems: string[],
): void {
    const queryLocations = new Map<string, string[]>();
    for (const { path, text } of rustFiles) {
        if (
            SESSION_SQL.test(text) &&
            !path.startsWith("crates/shared/lemma-session/")
        ) {
            problems.push(
                `${path}: only lemma-session may query sessions or messages tables`,
            );
        }
        if (
            PROVIDER_SQL.test(text) &&
            !path.startsWith("crates/shared/lemma-provider/")
        ) {
            problems.push(
                `${path}: only lemma-provider may query providers or web_providers tables`,
            );
        }
        for (const match of text.matchAll(MULTI_COLUMN_SQL)) {
            const normalized = (match[1] ?? "").replaceAll(/\s+/gu, " ").trim();
            const owners = queryLocations.get(normalized) ?? [];
            if (!owners.includes(path)) {
                owners.push(path);
                queryLocations.set(normalized, owners);
            }
        }
    }
    for (const [query, files] of queryLocations) {
        if (files.length > 1) {
            problems.push(
                `${files.join(", ")}: duplicate SQL query "${query.slice(0, 60)}…"; share a SqliteExecutor helper instead`,
            );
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
    for (const file of protoFiles) {
        if (!listed.has(file)) {
            problems.push(
                `${buildRsPath}: missing ${file} in connectrpc_build file list`,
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
        if (path.includes("/commonMain/") && COMMON_JVM_IMPORT.test(text)) {
            problems.push(
                `${path}: commonMain cannot import JVM-only libraries (java.*, okhttp3.*, com.connectrpc.*)`,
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

function productionDependencies(cargoToml: string): string[] {
    const section =
        cargoToml.split(/^\[dependencies\]\s*$/mu)[1]?.split(/^\[/mu)[0] ?? "";
    return [...section.matchAll(/^([a-z0-9_-]+)\s*[.=]/gmu)]
        .map((m) => m[1])
        .filter((name): name is string => name !== undefined);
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
