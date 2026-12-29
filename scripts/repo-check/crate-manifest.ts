export interface CrateManifest {
    path: string;
    text: string;
}

export type DependencyKind = "normal" | "dev" | "build";

export interface CrateDependency {
    /** Package name, also when the manifest renames the dependency. */
    name: string;
    kind: DependencyKind;
    features: readonly string[];
}

const DEPENDENCY_HEADER =
    /^\[(?:target\..+\.)?(dev-|build-)?dependencies(?:\.([A-Za-z0-9_-]+))?\]$/u;
const DEPENDENCY_KEY = /^([A-Za-z0-9_-]+)\s*[.=]/u;

export function manifestName(cargoToml: string): string | undefined {
    return /^\s*name\s*=\s*"([^"]+)"/mu.exec(cargoToml)?.[1];
}

/**
 * The dependencies of every section, target-specific ones and
 * `[dependencies.<name>]` tables included.
 */
export function manifestDependencies(cargoToml: string): CrateDependency[] {
    const entries: { key: string; kind: DependencyKind; text: string }[] = [];
    let section: { kind: DependencyKind; isTable: boolean } | undefined;
    for (const rawLine of cargoToml.split(/\r?\n/u)) {
        const line = rawLine.trim();
        const header = DEPENDENCY_HEADER.exec(line);
        if (header !== null) {
            const kind = dependencyKind(header[1]);
            const table = header[2];
            section = { kind, isTable: table !== undefined };
            if (table !== undefined) {
                entries.push({ key: table, kind, text: "" });
            }
            continue;
        }
        if (/^\[{1,2}[A-Za-z]/u.test(line)) {
            section = undefined;
            continue;
        }
        if (section === undefined) {
            continue;
        }
        const key = section.isTable
            ? undefined
            : DEPENDENCY_KEY.exec(rawLine)?.[1];
        const last = entries.at(-1);
        if (key !== undefined) {
            entries.push({ key, kind: section.kind, text: line });
        } else if (last !== undefined) {
            last.text += `\n${line}`;
        }
    }
    return entries.map(({ key, kind, text }) => ({
        name: /\bpackage\s*=\s*"([^"]+)"/u.exec(text)?.[1] ?? key,
        kind,
        features: featuresOf(text),
    }));
}

/** The names in the `features` array of one dependency. */
export function featuresOf(dependency: string): string[] {
    const list = /\bfeatures\s*=\s*\[([^\]]*)\]/u.exec(dependency)?.[1] ?? "";
    return [...list.matchAll(/"([^"]+)"/gu)].map((match) => match[1] ?? "");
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

function dependencyKind(prefix: string | undefined): DependencyKind {
    if (prefix === "dev-") {
        return "dev";
    }
    return prefix === "build-" ? "build" : "normal";
}
