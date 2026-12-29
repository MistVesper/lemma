import type { TFunction } from "i18next";

import { lastPathSegment } from "./path-segment";

/**
 * Short name of the bound `directories`: the default workspace without any, the
 * name of the first one, and how many more there are.
 */
export function directoriesLabel(
    directories: readonly string[],
    t: TFunction,
): string {
    const [first, ...others] = directories;
    if (first === undefined) {
        return t("sidebar.defaultWorkspace");
    }
    const name = lastPathSegment(first);
    return others.length === 0 ? name : `${name} +${others.length}`;
}
