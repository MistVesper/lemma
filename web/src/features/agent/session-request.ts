import type { ModelChoice } from "@/gen/surface/ModelChoice";
import type { ParamControl } from "@/gen/surface/ParamControl";
import type { ParamState } from "@/gen/surface/ParamState";
import type { WebSearchMode } from "@/gen/wire/WebSearchMode";
import {
    readStoredValue,
    removeStoredValue,
    writeStoredValue,
} from "@/store/useStoredValue";
import type { StorageKey, StoredCodec } from "@/store/useStoredValue";

/**
 * A session's stored request choices: its web search mode and, per model, the
 * switch and value of each request parameter.
 */
interface SessionRequest {
    webSearchMode: WebSearchMode | undefined;
    params: Record<string, Record<string, ParamState>>;
}

const WEB_SEARCH_MODES: readonly WebSearchMode[] = ["off", "builtin", "tool"];

/** Reads stored request choices, dropping anything malformed. */
export const SESSION_REQUEST_CODEC: StoredCodec<SessionRequest> = {
    parse: (raw) => {
        try {
            const parsed: unknown = JSON.parse(raw ?? "null");
            return parseSessionRequest(parsed);
        } catch {
            return parseSessionRequest(null);
        }
    },
    serialize: (request) => JSON.stringify(request),
};

/**
 * Storage key of a session's request choices; the home stage drafts under the
 * bare prefix until its first message creates a session.
 */
export function sessionRequestKey(sessionKey: string): StorageKey {
    return sessionKey === "" ? "lemma.request" : `lemma.request.${sessionKey}`;
}

/** Key of one model's parameters within a session's request choices. */
export function requestModelKey({ endpointId, model }: ModelChoice): string {
    return `${endpointId}/${model}`;
}

/**
 * `request` with one model's parameter states pinned, and the web search mode
 * of its turn when the session has not chosen one, so later changes to the
 * model's defaults leave the session as it was.
 */
export function pinModelRequest(
    request: SessionRequest,
    modelKey: string,
    params: readonly Pick<ParamControl, "name" | "state">[],
    webSearchMode: WebSearchMode,
): SessionRequest {
    return {
        webSearchMode: request.webSearchMode ?? webSearchMode,
        params: {
            ...request.params,
            [modelKey]: Object.fromEntries(
                params.map(({ name, state }) => [name, state]),
            ),
        },
    };
}

/**
 * Snapshots the home stage's request choices so the session its first message
 * creates adopts them once its ID arrives, clearing the home choices unless a
 * newer home draft or newer choice replaced them meanwhile.
 */
export function takeDraftRequest(): (
    sessionId: string,
    keepHomeChoices: boolean,
) => void {
    const draftKey = sessionRequestKey("");
    const snapshot = readStoredValue(draftKey, SESSION_REQUEST_CODEC);
    const serialized = SESSION_REQUEST_CODEC.serialize(snapshot);
    return (sessionId, keepHomeChoices) => {
        writeStoredValue(
            sessionRequestKey(sessionId),
            SESSION_REQUEST_CODEC,
            snapshot,
        );
        if (
            !keepHomeChoices &&
            SESSION_REQUEST_CODEC.serialize(
                readStoredValue(draftKey, SESSION_REQUEST_CODEC),
            ) === serialized
        ) {
            removeStoredValue(draftKey);
        }
    };
}

/** Drops the request choices of a deleted session. */
export function forgetSessionRequest(sessionId: string): void {
    removeStoredValue(sessionRequestKey(sessionId));
}

function parseSessionRequest(value: unknown): SessionRequest {
    const mode = field(value, "webSearchMode");
    const models = field(value, "params");
    return {
        webSearchMode: WEB_SEARCH_MODES.find((known) => known === mode),
        params: Object.fromEntries(
            entries(models).map(([key, states]) => [
                key,
                parseParamStates(states),
            ]),
        ),
    };
}

function parseParamStates(value: unknown): Record<string, ParamState> {
    return Object.fromEntries(
        entries(value).flatMap(([name, state]) => {
            const parsed = parseParamState(state);
            return parsed === undefined ? [] : [[name, parsed]];
        }),
    );
}

function parseParamState(value: unknown): ParamState | undefined {
    const on = field(value, "on");
    const stored = field(value, "value");
    if (typeof on !== "boolean") {
        return undefined;
    }
    switch (field(value, "kind")) {
        case "bool":
            return typeof stored === "boolean"
                ? { kind: "bool", on, value: stored }
                : undefined;
        case "choice":
            return typeof stored === "string"
                ? { kind: "choice", on, value: stored }
                : undefined;
        case "int":
            return typeof stored === "number" && Number.isFinite(stored)
                ? { kind: "int", on, value: toSafeInteger(stored) }
                : undefined;
        case "float":
            return typeof stored === "number" && Number.isFinite(stored)
                ? { kind: "float", on, value: stored }
                : undefined;
        case "list":
            return Array.isArray(stored)
                ? {
                      kind: "list",
                      on,
                      value: stored.filter(
                          (item): item is string => typeof item === "string",
                      ),
                  }
                : undefined;
        default:
            return undefined;
    }
}

/** The nearest integer to `value` that fits the 64-bit integers of the engine. */
function toSafeInteger(value: number): number {
    return Math.min(
        Math.max(Math.round(value), Number.MIN_SAFE_INTEGER),
        Number.MAX_SAFE_INTEGER,
    );
}

function field(value: unknown, name: string): unknown {
    return typeof value === "object" && value !== null
        ? Object.getOwnPropertyDescriptor(value, name)?.value
        : undefined;
}

function entries(value: unknown): [string, unknown][] {
    return typeof value === "object" && value !== null && !Array.isArray(value)
        ? Object.entries(value)
        : [];
}
