import fs from "node:fs";
import path from "node:path";
import { pathToFileURL } from "node:url";

import { ROOT_DIR } from "../shared/repository.ts";
import { isRecord } from "../shared/type-guards.ts";
import type { IconShape } from "./render-vector-drawable.ts";

const ICONS_DIR = path.join(
    ROOT_DIR,
    "node_modules/lucide-react/dist/esm/icons",
);
const ALIAS = /^export \{ default \} from '\.\/([a-z0-9-]+)\.mjs';/u;

/** Loads the shapes of Lucide icon `name`, following a renamed icon's alias. */
export async function loadLucideIcon(name: string): Promise<IconShape[]> {
    const file = path.join(ICONS_DIR, `${resolveIconName(name)}.mjs`);
    const icon: unknown = await import(pathToFileURL(file).href);
    const data = isRecord(icon) ? icon["__iconData"] : undefined;
    const node = isRecord(data) ? data["node"] : undefined;
    if (!Array.isArray(node) || !node.every((shape) => isIconShape(shape))) {
        throw new Error(`${name}: ${file} exports no icon shapes`);
    }
    return node;
}

/** The module name that defines Lucide icon `name`. */
export function resolveIconName(name: string): string {
    const source = fs.readFileSync(path.join(ICONS_DIR, `${name}.mjs`), "utf8");
    const target = ALIAS.exec(source)?.[1];
    return target === undefined ? name : resolveIconName(target);
}

function isIconShape(value: unknown): value is IconShape {
    return (
        Array.isArray(value) &&
        value.length === 2 &&
        typeof value[0] === "string" &&
        isRecord(value[1]) &&
        Object.values(value[1]).every(
            (attribute) => typeof attribute === "string",
        )
    );
}
