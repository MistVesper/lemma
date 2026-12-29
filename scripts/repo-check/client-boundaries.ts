import path from "node:path";

import type { TextEntry } from "./architecture-rules.ts";
import type { PathRule } from "./path-rules.ts";

const ANDROID_FEATURE =
    /^android-native\/src\/main\/kotlin\/.+\/ui\/([^/]+)\//u;
const ANDROID_UI_IMPORT =
    /^import\s+io\.github\.mistvesper\.lemma\.ui\.([a-z0-9_]+)\b/gmu;
const WEB_FEATURE = /^web\/src\/features\/([^/]+)\//u;
const WEB_FEATURE_TARGET = /^web\/src\/features\/([^/]+)(?:\/|$)/u;
const WEB_FEATURE_ALIAS = /^@\/features\/([^/]+)(?:\/|$)/u;
const TS_COMMENT = /\/\*[\s\S]*?\*\/|\/\/.*$/gmu;
const TS_SPECIFIER = /\b(?:from\s+|import\s*\(\s*|import\s+)["']([^"']+)["']/gu;

export const CLIENT_BOUNDARY_PATH_RULES: readonly PathRule[] = [
    { name: "ANDROID_FEATURE", pattern: ANDROID_FEATURE },
    { name: "WEB_FEATURE", pattern: WEB_FEATURE },
];

export function checkAndroidBoundaries(
    kotlinFiles: readonly TextEntry[],
    problems: string[],
): void {
    for (const { path: filePath, text } of kotlinFiles) {
        const feature = ANDROID_FEATURE.exec(filePath)?.[1];
        if (feature === undefined || feature === "components") {
            continue;
        }
        for (const match of text.matchAll(ANDROID_UI_IMPORT)) {
            const target = match[1];
            if (
                target !== undefined &&
                target !== feature &&
                target !== "components"
            ) {
                problems.push(
                    `${filePath}: ui/${feature} cannot import sibling feature ui/${target}`,
                );
            }
        }
    }
}

export function checkWebFeatureBoundaries(
    webFiles: readonly TextEntry[],
    problems: string[],
): void {
    for (const { path: filePath, text } of webFiles) {
        const feature = WEB_FEATURE.exec(filePath)?.[1];
        if (feature === undefined) {
            continue;
        }
        const dir = path.posix.dirname(filePath);
        const code = text.replaceAll(TS_COMMENT, "");
        for (const match of code.matchAll(TS_SPECIFIER)) {
            const specifier = match[1];
            if (specifier === undefined) {
                continue;
            }
            const target = targetWebFeature(dir, specifier);
            if (target !== undefined && target !== feature) {
                problems.push(
                    `${filePath}: features/${feature} cannot import sibling feature features/${target}`,
                );
            }
        }
    }
}

function targetWebFeature(dir: string, specifier: string): string | undefined {
    const aliasTarget = WEB_FEATURE_ALIAS.exec(specifier)?.[1];
    if (aliasTarget !== undefined) {
        return aliasTarget;
    }
    if (!specifier.startsWith(".")) {
        return undefined;
    }
    const resolved = path.posix.normalize(path.posix.join(dir, specifier));
    return WEB_FEATURE_TARGET.exec(resolved)?.[1];
}
