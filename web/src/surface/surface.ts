import type { ListedSession } from "@/gen/surface/ListedSession";
import type { ModelCapabilityBadge } from "@/gen/surface/ModelCapabilityBadge";
import type { ParamControl } from "@/gen/surface/ParamControl";
import type { ResolvedVendor } from "@/gen/surface/ResolvedVendor";
import type { SurfaceInput } from "@/gen/surface/SurfaceInput";
import type { SurfaceOutput } from "@/gen/surface/SurfaceOutput";
import type { TreeRow } from "@/gen/surface/TreeRow";
import type { ApiFormat } from "@/gen/wire/ApiFormat";
import type { CapabilityKey } from "@/gen/wire/CapabilityKey";
import type { ModelChoice } from "@/gen/wire/ModelChoice";
import type { ParamSpec } from "@/gen/wire/ParamSpec";
import type { ParamState } from "@/gen/wire/ParamState";
import type { Provider } from "@/gen/wire/Provider";
import type { SessionListFrame } from "@/gen/wire/SessionListFrame";
import type { TurnParams } from "@/gen/wire/TurnParams";
import type { WebSearchMode } from "@/gen/wire/WebSearchMode";

import { evaluate, read, surfaceExports, write } from "./surface-module";

/** View state of one open session, held by `surface.wasm` until `destroy`. */
export class SessionSurfaceHandle {
    readonly #id: number;

    constructor(sessionId: string) {
        this.#id = write(sessionId).create();
    }

    /** Applies `input` at `nowMs` (Unix ms) and returns the updated output. */
    apply(input: SurfaceInput, nowMs: number): SurfaceOutput {
        return read("apply", write({ input, nowMs }).apply(this.#id));
    }

    /** Session tree rows, omitting messages the engine has not settled. */
    tree(): TreeRow[] {
        return read("tree", surfaceExports().tree(this.#id));
    }

    /** Frees the session; `apply` and `tree` throw afterwards. */
    destroy(): void {
        surfaceExports().destroy(this.#id);
    }
}

/** The session list, held by `surface.wasm` until `destroy`. */
export interface SessionListHandle {
    /** Applies a `WatchSessions` frame and returns rows ordered by update. */
    apply: (frame: SessionListFrame) => ListedSession[];
    /** Selects `openSessionId` (or none), clearing its ended-run mark. */
    select: (openSessionId: string | null) => ListedSession[];
    /** Frees the list; `apply` and `select` throw afterwards. */
    destroy: () => void;
}

/** Creates the session list before any frame has arrived. */
export function createSessionList(): SessionListHandle {
    const id = surfaceExports().create_list();
    return {
        apply: (frame) => read("apply_list", write(frame).apply_list(id)),
        select: (openSessionId) =>
            read("select_list", write(openSessionId).select_list(id)),
        destroy: () => surfaceExports().destroy_list(id),
    };
}

/**
 * The model to select: `lastUsed`, the latest reply model on the active path,
 * then `stored`, the saved choice, then the first model `providers` offers;
 * `null` when no provider offers any.
 */
export function pickModel(
    providers: readonly Provider[],
    lastUsed: ModelChoice | undefined,
    stored: ModelChoice | undefined,
): ModelChoice | null {
    return evaluate("pickModel", {
        providers,
        lastUsed: lastUsed ?? null,
        stored: stored ?? null,
    });
}

/** The wait before a watch reconnects after `attempt` failures in a row. */
export function reconnectDelayMs(attempt: number): number {
    return evaluate("reconnectDelayMs", { attempt });
}

/** Whether a model mounts the web search its vendor offers under `apiFormat`. */
export function offersBuiltinWebSearch(
    apiFormat: ApiFormat,
    capabilities: readonly CapabilityKey[],
    specs: readonly ParamSpec[],
): boolean {
    return evaluate("offersBuiltinWebSearch", {
        apiFormat,
        capabilities,
        specs,
    });
}

/**
 * The web search mode of a turn: `chosen` while the model supports it, else
 * local tools for a model that calls tools and off for the rest.
 */
export function webSearchModeFor(
    chosen: WebSearchMode | undefined,
    apiFormat: ApiFormat,
    capabilities: readonly CapabilityKey[],
    specs: readonly ParamSpec[],
): WebSearchMode {
    return evaluate("webSearchModeFor", {
        chosen: chosen ?? null,
        apiFormat,
        capabilities,
        specs,
    });
}

/**
 * The request parameters `specs` mounts on a model, with the `stored` session
 * states fitted to their domains.
 */
export function paramControls(
    apiFormat: ApiFormat,
    specs: readonly ParamSpec[],
    stored: Readonly<Record<string, ParamState>>,
): ParamControl[] {
    return evaluate("paramControls", { apiFormat, specs, stored });
}

/**
 * The switched-on `controls` as the parameters of a turn; those of the web
 * surface are sent only in the `builtin` mode.
 */
export function turnParams(
    controls: readonly ParamControl[],
    webSearchMode: WebSearchMode,
): TurnParams {
    return evaluate("turnParams", { controls, webSearchMode });
}

/** Whether `capabilities` holds capability `key`; `false` for unknown keys. */
export function capabilityEnabled(
    capabilities: readonly CapabilityKey[],
    key: string,
): boolean {
    return evaluate("capabilityEnabled", { capabilities, key });
}

/**
 * Adds capability `key` to `capabilities` or removes it, keeping entries in
 * catalog order; keys `apiFormat` does not offer leave them unchanged.
 */
export function withCapability(
    apiFormat: ApiFormat,
    capabilities: readonly CapabilityKey[],
    key: string,
    enabled: boolean,
): CapabilityKey[] {
    return evaluate("withCapability", {
        apiFormat,
        capabilities,
        key,
        enabled,
    });
}

/** Capability badges a model displays under `apiFormat`, in display order. */
export function modelCapabilityBadges(
    apiFormat: ApiFormat,
    capabilities: readonly CapabilityKey[],
    specs: readonly ParamSpec[],
): ModelCapabilityBadge[] {
    return evaluate("modelCapabilityBadges", {
        apiFormat,
        capabilities,
        specs,
    });
}

/**
 * Inserts, replaces, or removes parameter `key` in `params`, keeping entries in
 * catalog order for `apiFormat`.
 */
export function withModelParam(
    apiFormat: ApiFormat,
    params: readonly ParamSpec[],
    key: string,
    nextSpec: ParamSpec | undefined,
): ParamSpec[] {
    return evaluate("withModelParam", {
        apiFormat,
        params,
        key,
        nextSpec: nextSpec ?? null,
    });
}

/**
 * The vendor of a model: the declared `vendor`, else the one whose official API
 * `baseUrl` addresses, else the one `modelId` names; `null` without any.
 */
export function resolveModelVendor(
    vendor: string,
    modelId: string,
    baseUrl: string,
): ResolvedVendor | null {
    return evaluate("resolveModelVendor", { vendor, modelId, baseUrl });
}
