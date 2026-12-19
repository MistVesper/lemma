import { fail } from "./message-entry.ts";
import type { MessageEntry } from "./message-entry.ts";

const PROTO_PATH = "proto/lemma/v1/errors.proto";
const NAMESPACE = "failure";
const FAILURE_MESSAGE = "Failure";
const KIND_ONEOF = "kind";
const FIELD_VIOLATION_MESSAGE = "FieldViolation";
const FIELD_VIOLATION_KIND = "invalidArgument";
const FIELD_VIOLATION_REASON = "REASON_FIELD";
const RULE_GROUP = "rule";
const RULE_PARAM = "field";
const UNSPECIFIED_SUFFIX = "_UNSPECIFIED";
const COMMENT = /\/\*[\s\S]*?\*\/|\/\/[^\n]*/gu;
const MESSAGE =
    /\bmessage\s+([A-Za-z_][A-Za-z0-9_]*)\s*\{((?:[^{}]|\{[^{}]*\})*)\}/gu;
const ENUM = /\benum\s+([A-Za-z_][A-Za-z0-9_]*)\s*\{([^{}]*)\}/gu;
const ONEOF = /\boneof\s+([A-Za-z_][A-Za-z0-9_]*)\s*\{([^{}]*)\}/gu;
const ENUM_VALUE = /^[A-Z][A-Z0-9_]*$/u;

interface ProtoEnum {
    name: string;
    values: string[];
}

interface ProtoField {
    type: string;
    name: string;
}

interface ProtoOneof {
    name: string;
    fields: ProtoField[];
}

interface ProtoMessage {
    name: string;
    enums: ProtoEnum[];
    oneofs: ProtoOneof[];
}

interface ProtoBlock {
    name: string;
    body: string;
}

export function checkFailureKeys(
    proto: string,
    entries: MessageEntry[],
    file: string,
): void {
    const expected = failureKeys(proto);
    const declared = entries.map((entry) => entry.keyPath.join("."));
    const missing = expected.filter((key) => !declared.includes(key));
    const extra = declared.filter((key) => !expected.includes(key));
    if (missing.length > 0 || extra.length > 0) {
        throw new Error(
            `${file}: ${NAMESPACE} keys differ from ${PROTO_PATH}: ${difference(missing, extra)}`,
        );
    }
    for (const entry of entries) {
        checkEntry(entry, file);
    }
}

function difference(missing: string[], extra: string[]): string {
    const parts: string[] = [];
    if (missing.length > 0) {
        parts.push(`missing ${missing.join(", ")}`);
    }
    if (extra.length > 0) {
        parts.push(`extra ${extra.join(", ")}`);
    }
    return parts.join("; ");
}

function checkEntry(entry: MessageEntry, file: string): void {
    const params = Object.keys(entry.params);
    if (
        entry.keyPath[1] === RULE_GROUP &&
        (params.length !== 1 ||
            params[0] !== RULE_PARAM ||
            entry.params[RULE_PARAM] !== "string")
    ) {
        fail(
            file,
            entry.keyPath,
            `must declare only the ${RULE_PARAM} string parameter`,
        );
    }
    if (
        !entry.platforms.includes("web") ||
        !entry.platforms.includes("android")
    ) {
        fail(file, entry.keyPath, "must target web and android");
    }
}

function failureKeys(proto: string): string[] {
    const messages = readMessages(proto);
    const kinds = oneofOf(
        messageOf(messages, FAILURE_MESSAGE),
        KIND_ONEOF,
    ).fields;
    const violation = messageOf(messages, FIELD_VIOLATION_MESSAGE);
    return [
        ...kinds.flatMap((kind) => kindKeys(messages, kind)),
        ...violation.enums.flatMap((enumeration) =>
            enumKeys(lowerCamel(enumeration.name), enumeration, []),
        ),
    ];
}

function kindKeys(messages: ProtoMessage[], kind: ProtoField): string[] {
    const enumeration = reasonEnum(messageOf(messages, kind.type));
    const group = lowerCamel(kind.name);
    const excluded =
        group === FIELD_VIOLATION_KIND ? [FIELD_VIOLATION_REASON] : [];
    return enumKeys(group, enumeration, excluded);
}

function enumKeys(
    group: string,
    enumeration: ProtoEnum,
    excluded: string[],
): string[] {
    const prefix = `${screamingSnake(enumeration.name)}_`;
    return enumeration.values
        .filter((value) => !value.endsWith(UNSPECIFIED_SUFFIX))
        .filter((value) => !excluded.includes(value))
        .map(
            (value) =>
                `${NAMESPACE}.${group}.${lowerCamel(value.slice(prefix.length))}`,
        );
}

function messageOf(messages: ProtoMessage[], name: string): ProtoMessage {
    const message = messages.find((candidate) => candidate.name === name);
    if (message === undefined) {
        throw new Error(`${PROTO_PATH}: message ${name} is not declared`);
    }
    return message;
}

function oneofOf(message: ProtoMessage, name: string): ProtoOneof {
    const oneof = message.oneofs.find((candidate) => candidate.name === name);
    if (oneof === undefined) {
        throw new Error(
            `${PROTO_PATH}: oneof ${message.name}.${name} is not declared`,
        );
    }
    return oneof;
}

function reasonEnum(message: ProtoMessage): ProtoEnum {
    const [enumeration, ...rest] = message.enums;
    if (enumeration === undefined || rest.length > 0) {
        throw new Error(
            `${PROTO_PATH}: message ${message.name} must declare exactly one enum`,
        );
    }
    return enumeration;
}

function readMessages(proto: string): ProtoMessage[] {
    const source = proto.replaceAll(COMMENT, "");
    return blocks(source, MESSAGE).map((message) => ({
        name: message.name,
        enums: blocks(message.body, ENUM).map((enumeration) => ({
            name: enumeration.name,
            values: enumValues(enumeration.body),
        })),
        oneofs: blocks(message.body, ONEOF).map((oneof) => ({
            name: oneof.name,
            fields: fields(oneof.body),
        })),
    }));
}

function blocks(source: string, pattern: RegExp): ProtoBlock[] {
    return [...source.matchAll(pattern)].map((match) => ({
        name: match[1] ?? "",
        body: match[2] ?? "",
    }));
}

function enumValues(body: string): string[] {
    return body
        .split(";")
        .map((statement) => statement.trim())
        .filter((statement) => statement !== "")
        .map((statement) => statement.split("=")[0]?.trim() ?? "")
        .filter((name) => ENUM_VALUE.test(name));
}

function fields(body: string): ProtoField[] {
    return body
        .split(";")
        .map((statement) => statement.trim())
        .filter(
            (statement) =>
                statement !== "" &&
                statement.includes("=") &&
                !statement.startsWith("option"),
        )
        .map((statement) => {
            const tokens = (statement.split("=")[0] ?? "").trim().split(/\s+/u);
            return { type: tokens.at(-2) ?? "", name: tokens.at(-1) ?? "" };
        });
}

function lowerCamel(name: string): string {
    return name
        .toLowerCase()
        .split("_")
        .filter((word) => word !== "")
        .map((word, index) =>
            index === 0
                ? word
                : `${word.charAt(0).toUpperCase()}${word.slice(1)}`,
        )
        .join("");
}

function screamingSnake(name: string): string {
    return name.replaceAll(/([a-z0-9])([A-Z])/gu, "$1_$2").toUpperCase();
}
