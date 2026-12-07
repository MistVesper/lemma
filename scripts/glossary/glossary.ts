import fs from "node:fs";
import path from "node:path";
import { parse } from "yaml";

import { ROOT_DIR, readText } from "../shared/repository.ts";
import { isRecord } from "../shared/type-guards.ts";

export const GLOSSARY_YAML = "docs/glossary/glossary.yaml";

export interface BilingualText {
    en: string;
    zh: string;
}

export interface DomainEntry {
    en: string;
    zh: string;
    forbidZh: string[];
    termTable: boolean;
    anchors: string[];
    def: BilingualText;
}

export interface DomainSection {
    id: string;
    title: BilingualText;
    entries: DomainEntry[];
}

export interface TermEntry {
    en: string;
    zh: string;
    forbidZh: string[];
    note?: BilingualText;
}

export interface TermGroup {
    id: string;
    title: BilingualText;
    entries: TermEntry[];
}

export interface GlossarySource {
    sections: DomainSection[];
    terminology: TermGroup[];
}

export function readGlossary(file = GLOSSARY_YAML): GlossarySource {
    const text = readText(file);
    if (text === null) {
        throw new Error(`${file} is missing`);
    }
    return parseGlossary(parse(text), file);
}

export function parseGlossary(
    raw: unknown,
    file = GLOSSARY_YAML,
): GlossarySource {
    if (!isRecord(raw)) {
        throw new TypeError(`${file}: root must be a YAML mapping`);
    }
    const rawSections = raw["sections"];
    const rawTerminology = raw["terminology"];
    if (!Array.isArray(rawSections) || rawSections.length === 0) {
        throw new TypeError(`${file}: sections must be a non-empty list`);
    }
    if (!Array.isArray(rawTerminology) || rawTerminology.length === 0) {
        throw new TypeError(`${file}: terminology must be a non-empty list`);
    }
    const sections = rawSections.map((item, idx) =>
        parseDomainSection(item, `${file}: sections[${idx}]`),
    );
    const terminology = rawTerminology.map((item, idx) =>
        parseTermGroup(item, `${file}: terminology[${idx}]`),
    );
    return { sections, terminology };
}

export function checkGlossaryAnchors(
    glossary: GlossarySource,
    rootDir = ROOT_DIR,
): string[] {
    const problems: string[] = [];
    for (const section of glossary.sections) {
        for (const entry of section.entries) {
            for (const anchor of entry.anchors) {
                if (!fs.existsSync(path.join(rootDir, anchor))) {
                    problems.push(
                        `${GLOSSARY_YAML}: missing anchor path "${anchor}" for term "${entry.en}"`,
                    );
                }
            }
        }
    }
    return problems;
}

function parseDomainSection(raw: unknown, where: string): DomainSection {
    if (!isRecord(raw)) {
        throw new TypeError(`${where}: must be an object`);
    }
    const id = requireString(raw["id"], `${where}.id`);
    const title = parseBilingual(raw["title"], `${where}.title`);
    const entries = raw["entries"];
    if (!Array.isArray(entries) || entries.length === 0) {
        throw new TypeError(`${where}.entries: must be a non-empty list`);
    }
    return {
        id,
        title,
        entries: entries.map((item, idx) =>
            parseDomainEntry(item, `${where}.entries[${idx}]`),
        ),
    };
}

function parseDomainEntry(raw: unknown, where: string): DomainEntry {
    if (!isRecord(raw)) {
        throw new TypeError(`${where}: must be an object`);
    }
    const en = requireString(raw["en"], `${where}.en`);
    const zh = requireString(raw["zh"], `${where}.zh`);
    const forbidZh = parseOptionalStringList(
        raw["forbid_zh"],
        `${where}.forbid_zh`,
    );
    const termTable = raw["term_table"] === true;
    const anchors = parseRequiredStringList(raw["anchors"], `${where}.anchors`);
    const def = parseBilingual(raw["def"], `${where}.def`);
    return { en, zh, forbidZh, termTable, anchors, def };
}

function parseTermGroup(raw: unknown, where: string): TermGroup {
    if (!isRecord(raw)) {
        throw new TypeError(`${where}: must be an object`);
    }
    const id = requireString(raw["id"], `${where}.id`);
    const title = parseBilingual(raw["title"], `${where}.title`);
    const entries = raw["entries"];
    if (!Array.isArray(entries) || entries.length === 0) {
        throw new TypeError(`${where}.entries: must be a non-empty list`);
    }
    return {
        id,
        title,
        entries: entries.map((item, idx) =>
            parseTermEntry(item, `${where}.entries[${idx}]`),
        ),
    };
}

function parseTermEntry(raw: unknown, where: string): TermEntry {
    if (!isRecord(raw)) {
        throw new TypeError(`${where}: must be an object`);
    }
    const en = requireString(raw["en"], `${where}.en`);
    const zh = requireString(raw["zh"], `${where}.zh`);
    const forbidZh = parseOptionalStringList(
        raw["forbid_zh"],
        `${where}.forbid_zh`,
    );
    const rawNote = raw["note"];
    if (rawNote === undefined) {
        return { en, zh, forbidZh };
    }
    return {
        en,
        zh,
        forbidZh,
        note: parseBilingual(rawNote, `${where}.note`),
    };
}

function parseBilingual(raw: unknown, where: string): BilingualText {
    if (!isRecord(raw)) {
        throw new TypeError(`${where}: must contain en and zh strings`);
    }
    return {
        en: requireString(raw["en"], `${where}.en`),
        zh: requireString(raw["zh"], `${where}.zh`),
    };
}

function requireString(raw: unknown, where: string): string {
    if (typeof raw !== "string" || raw.trim() === "") {
        throw new TypeError(`${where}: must be a non-empty string`);
    }
    return raw;
}

function parseOptionalStringList(raw: unknown, where: string): string[] {
    if (raw === undefined) {
        return [];
    }
    if (!Array.isArray(raw)) {
        throw new TypeError(`${where}: must be a list of strings`);
    }
    return raw.map((item, idx) => requireString(item, `${where}[${idx}]`));
}

function parseRequiredStringList(raw: unknown, where: string): string[] {
    if (!Array.isArray(raw) || raw.length === 0) {
        throw new TypeError(`${where}: must be a non-empty list of strings`);
    }
    return raw.map((item, idx) => requireString(item, `${where}[${idx}]`));
}
