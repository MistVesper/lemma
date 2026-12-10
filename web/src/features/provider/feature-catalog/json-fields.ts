import type { JsonObject, JsonValue } from "@bufbuild/protobuf";

/** A JSON object holding only the defined `fields`. */
export function jsonObject(
    fields: Record<string, JsonValue | undefined>,
): JsonObject {
    return Object.fromEntries(
        Object.entries(fields).filter(
            (entry): entry is [string, JsonValue] => entry[1] !== undefined,
        ),
    );
}

/** The value at `path` inside nested JSON objects, when every step exists. */
export function jsonAt(json: JsonValue, path: string[]): JsonValue | undefined {
    let node: JsonValue | undefined = json;
    for (const key of path) {
        node =
            typeof node === "object" && node !== null && !Array.isArray(node)
                ? node[key]
                : undefined;
    }
    return node;
}

/** The numbers of a JSON list; proto JSON omits empty lists. */
export function jsonNumbers(json: JsonValue | undefined): number[] {
    return Array.isArray(json)
        ? json.filter((item) => typeof item === "number")
        : [];
}

export function jsonNumber(json: JsonValue | undefined): number | undefined {
    return typeof json === "number" ? json : undefined;
}

/** A number proto JSON omits when it is zero. */
export function jsonNumberOrZero(json: JsonValue | undefined): number {
    return jsonNumber(json) ?? 0;
}

export function jsonBoolean(json: JsonValue | undefined): boolean | undefined {
    return typeof json === "boolean" ? json : undefined;
}
