import { git, readText } from "../shared/repository.ts";
import type { MessageEntry, Platform } from "./message-entry.ts";
import { androidName } from "./render-android.ts";

/** Source directories of each client with the form its message references take. */
const REFERENCES: Record<Platform, Record<string, RegExp>> = {
    web: {
        "web/src": /["'`]([A-Za-z]+(?:\.[A-Za-z0-9_]+)+)["'`]/gu,
        "desktop/src": /\b([A-Za-z]+(?:\.[A-Za-z0-9_]+)+)\b/gu,
    },
    android: {
        "android-native/src/main": /\bR\.(?:string|plurals)\.([a-z0-9_]+)/gu,
    },
};
const SOURCE_FILE = /(?<!\.test)\.(?:tsx?|kt)$/u;
/** Namespaces the clients index with a key from the engine. */
const INDEXED_NAMESPACES: Record<string, true> = {
    failure: true,
    modelFeature: true,
};

/**
 * Keys of the `entries` declared for `platform` that its client sources never
 * name, leaving out the namespaces they index with a key from the engine.
 */
export function unusedKeys(
    entries: MessageEntry[],
    platform: Platform,
): string[] {
    const used = referencedNames(platform);
    return entries
        .filter(
            ({ keyPath, platforms }) =>
                platforms.includes(platform) &&
                !Object.hasOwn(INDEXED_NAMESPACES, keyPath[0] ?? ""),
        )
        .filter(
            ({ keyPath }) =>
                !used.has(
                    platform === "web"
                        ? keyPath.join(".")
                        : androidName(keyPath),
                ),
        )
        .map(({ keyPath }) => keyPath.join("."));
}

function referencedNames(platform: Platform): Set<string> {
    const names = new Set<string>();
    for (const [directory, reference] of Object.entries(REFERENCES[platform])) {
        const files = git([
            "ls-files",
            "--cached",
            "--others",
            "--exclude-standard",
            "--",
            directory,
        ]).split("\n");
        for (const file of files.filter((name) => SOURCE_FILE.test(name))) {
            for (const match of (readText(file) ?? "").matchAll(reference)) {
                names.add(match[1] ?? "");
            }
        }
    }
    return names;
}
