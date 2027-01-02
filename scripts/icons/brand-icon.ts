import fs from "node:fs";
import path from "node:path";

import { ROOT_DIR } from "../shared/repository.ts";

const BRANDS_DIR = path.join(
    ROOT_DIR,
    "node_modules/@lobehub/icons-static-svg/icons",
);
const VIEW_BOX = 'viewBox="0 0 24 24"';
const FILL_RULE = 'fill-rule="evenodd"';
const TITLE = /<title>[^<]*<\/title>/u;
const PATH = /<path d="([^"]+)"><\/path>/gu;

/** Loads the path data of LobeHub icon `name` in document order. */
export function loadBrandPaths(name: string): string[] {
    return readBrandPaths(
        name,
        fs.readFileSync(path.join(BRANDS_DIR, `${name}.svg`), "utf8"),
    );
}

/**
 * The path data of `svg`, a single-color mark on a 24-unit grid with the
 * even-odd fill rule. Throws when `svg` holds anything else.
 */
export function readBrandPaths(name: string, svg: string): string[] {
    const [root = "", ...rest] = svg.split(/(?<=^<svg[^>]*>)/u);
    if (!root.includes(VIEW_BOX) || !root.includes(FILL_RULE)) {
        throw new Error(`${name}: expected ${VIEW_BOX} and ${FILL_RULE}`);
    }
    const body = rest.join("").replace(TITLE, "");
    const paths = [...body.matchAll(PATH)].map(([, data = ""]) => data);
    const unread = body.replaceAll(PATH, "").trim();
    if (paths.length === 0 || unread !== "</svg>") {
        throw new Error(`${name}: expected only plain paths`);
    }
    return paths;
}
