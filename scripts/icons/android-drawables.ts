import fs from "node:fs";
import path from "node:path";

import {
    ANDROID_BRANDS,
    ANDROID_ICONS,
    HAND_AUTHORED_DRAWABLES,
} from "./android-icons.ts";
import { loadBrandPaths } from "./brand-icon.ts";
import { expandPathData } from "./expand-path-data.ts";
import { loadLucideIcon } from "./lucide-icon.ts";
import {
    renderBrandDrawable,
    renderVectorDrawable,
} from "./render-vector-drawable.ts";

/** Renders every icon and vendor mark, keyed by drawable file name. */
export async function renderAndroidDrawables(): Promise<Map<string, string>> {
    const icons = await Promise.all(
        ANDROID_ICONS.map(async (name): Promise<[string, string]> => [
            `icon_${name.replaceAll("-", "_")}.xml`,
            renderVectorDrawable(name, await loadLucideIcon(name)),
        ]),
    );
    const brands = ANDROID_BRANDS.map(
        ({ drawable, source, omittedPaths }): [string, string] => {
            const paths = loadBrandPaths(source).filter(
                (_, index) => !omittedPaths.includes(index),
            );
            return [
                `${drawable}.xml`,
                renderBrandDrawable(
                    paths.map((data) => expandPathData(source, data)),
                ),
            ];
        },
    );
    return new Map([...icons, ...brands]);
}

/**
 * Compares the `icon_*.xml` and `brand_*.xml` files in `directory` with
 * `drawables` byte for byte and reports each stale, missing, or unlisted file.
 */
export function findDrawableProblems(
    directory: string,
    drawables: ReadonlyMap<string, string>,
): string[] {
    const present = new Set(
        fs
            .readdirSync(directory)
            .filter((file) => /^(?:icon|brand)_.*\.xml$/u.test(file)),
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
                `${file}: neither generated nor in HAND_AUTHORED_DRAWABLES`,
            );
        }
    }
    return problems;
}
