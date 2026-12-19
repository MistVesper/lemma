import fs from "node:fs";
import path from "node:path";
import { parse } from "yaml";

import { isRecord } from "../shared/type-guards.ts";
import { fail, readEntry } from "./message-entry.ts";
import type { MessageEntry } from "./message-entry.ts";

export const MESSAGE_DIR = "i18n/messages";

export function readI18nSources(directory: string): MessageEntry[] {
    const files = fs
        .readdirSync(directory)
        .filter((file) => file.endsWith(".yaml"))
        .toSorted();
    return files.flatMap((file) => readI18nFile(path.join(directory, file)));
}

export function readI18nFile(file: string): MessageEntry[] {
    const source: unknown = parse(fs.readFileSync(file, "utf8"));
    return readI18nSource(source, file);
}

export function readI18nSource(source: unknown, file: string): MessageEntry[] {
    if (!isRecord(source)) {
        fail(file, [], "must contain a message tree");
    }
    const entries: MessageEntry[] = [];
    readGroup(source, file, [], entries);
    return entries;
}

function readGroup(
    group: Record<string, unknown>,
    file: string,
    prefix: string[],
    entries: MessageEntry[],
): void {
    for (const [key, value] of Object.entries(group)) {
        const keyPath = [...prefix, key];
        if (!isRecord(value)) {
            fail(file, keyPath, "must be a group or message entry");
        }
        if (Object.hasOwn(value, "en") || Object.hasOwn(value, "zh")) {
            entries.push(readEntry(value, file, keyPath));
        } else {
            readGroup(value, file, keyPath, entries);
        }
    }
}
