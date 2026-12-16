import { modelCapabilities } from "@/features/provider";
import type {
    ParamCatalogItem,
    ParamState,
    RequestParam,
} from "@/features/provider";
import { WebSearchMode } from "@/gen/lemma/v1/agent_pb";
import type { Model } from "@/gen/lemma/v1/provider_pb";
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
export interface SessionRequest {
    webSearchMode: WebSearchMode | undefined;
    params: Record<string, Record<string, ParamState>>;
}

const WEB_SEARCH_MODES = [
    WebSearchMode.OFF,
    WebSearchMode.BUILTIN,
    WebSearchMode.TOOL,
] as const;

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
export function requestModelKey(providerId: string, model: string): string {
    return `${providerId}/${model}`;
}

/**
 * The web search mode of a turn on `model`: the session's choice while the
 * model supports it, else local tools for models that call tools and off for
 * the rest.
 */
export function webSearchModeFor(
    chosen: WebSearchMode | undefined,
    model: Pick<Model, "capabilities" | "params"> | undefined,
    paramCatalog: readonly ParamCatalogItem[],
): WebSearchMode {
    if (
        chosen !== undefined &&
        (chosen !== WebSearchMode.BUILTIN ||
            hasBuiltinWebSearch(model, paramCatalog))
    ) {
        return chosen;
    }
    return model === undefined || model.capabilities?.tools === true
        ? WebSearchMode.TOOL
        : WebSearchMode.OFF;
}

/**
 * Whether `model` declares built-in web search through its capabilities or a
 * web parameter of `paramCatalog`.
 */
export function hasBuiltinWebSearch(
    model: Pick<Model, "capabilities" | "params"> | undefined,
    paramCatalog: readonly ParamCatalogItem[],
): boolean {
    return (
        model !== undefined &&
        modelCapabilities(model, paramCatalog).includes("web")
    );
}

/**
 * `request` with one model's parameter states pinned, and the web search mode
 * of its turn when the session has not chosen one, so later changes to the
 * model's defaults leave the session as it was.
 */
export function pinModelRequest(
    request: SessionRequest,
    modelKey: string,
    params: readonly RequestParam[],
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
 * Moves the home stage's request choices to the session its first message
 * created.
 */
export function adoptDraftRequest(sessionId: string): void {
    const draftKey = sessionRequestKey("");
    writeStoredValue(
        sessionRequestKey(sessionId),
        SESSION_REQUEST_CODEC,
        readStoredValue(draftKey, SESSION_REQUEST_CODEC),
    );
    removeStoredValue(draftKey);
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
                ? { kind: "int", on, value: Math.round(stored) }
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
