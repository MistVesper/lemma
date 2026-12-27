import fs from "node:fs";
import path from "node:path";

import { ANDROID_ICONS, HAND_AUTHORED_DRAWABLES } from "./android-icons.ts";
import { loadLucideIcon } from "./lucide-icon.ts";
import { renderVectorDrawable } from "./render-vector-drawable.ts";

/** Renders every icon of the manifest, keyed by drawable file name. */
export async function renderAndroidDrawables(): Promise<Map<string, string>> {
    const entries = await Promise.all(
        ANDROID_ICONS.map(async (name): Promise<[string, string]> => [
            `icon_${name.replaceAll("-", "_")}.xml`,
            renderVectorDrawable(name, await loadLucideIcon(name)),
        ]),
    );
    return new Map(entries);
}

/**
 * Compares the `icon_*.xml` files in `directory` with `drawables` byte for byte
 * and reports each stale, missing, or unlisted file.
 */
export function findDrawableProblems(
    directory: string,
    drawables: ReadonlyMap<string, string>,
): string[] {
    const present = new Set(
        fs
            .readdirSync(directory)
            .filter((file) => /^icon_.*\.xml$/u.test(file)),
    );
    const problems: string[] = [];
    for (const [file, expected] of drawables) {
        if (!present.has(file)) {
            problems.push(`${file}: missing`);
        } else if (
            !fs
                .readFileSync(path.join(directory, file))
                .equals(Buffer.from(expected, "utf8"))
        ) {
            problems.push(`${file}: out of date`);
        }
    }
    for (const file of present) {
        if (!drawables.has(file) && !HAND_AUTHORED_DRAWABLES.has(file)) {
            problems.push(
                `${file}: neither in ANDROID_ICONS nor in HAND_AUTHORED_DRAWABLES`,
            );
        }
    }
    return problems;
}
