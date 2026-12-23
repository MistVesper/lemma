import initSurface from "@/gen/surface.wasm?init";
import type { ModelChoice } from "@/gen/surface/ModelChoice";
import type { ParamControl } from "@/gen/surface/ParamControl";
import type { ParamState } from "@/gen/surface/ParamState";
import type { SurfaceInput } from "@/gen/surface/SurfaceInput";
import type { SurfaceOutput } from "@/gen/surface/SurfaceOutput";
import type { TreeRow } from "@/gen/surface/TreeRow";
import type { ApiFormat } from "@/gen/wire/ApiFormat";
import type { ModelCapabilities } from "@/gen/wire/ModelCapabilities";
import type { ParamSpec } from "@/gen/wire/ParamSpec";
import type { Provider } from "@/gen/wire/Provider";
import type { SessionStatus } from "@/gen/wire/SessionStatus";
import type { TurnParams } from "@/gen/wire/TurnParams";
import type { WebSearchMode } from "@/gen/wire/WebSearchMode";

/** The exports of `surface.wasm`, which `lemma-surface` defines in `wasm.rs`. */
interface SurfaceExports {
    readonly memory: WebAssembly.Memory;
    reserve: (length: number) => number;
    output: () => number;
    create: () => number;
    destroy: (id: number) => void;
    apply: (id: number) => number;
    tree: (id: number) => number;
    evaluate: () => number;
}

/** The result of each stateless function. */
interface FunctionResults {
    pickModel: ModelChoice | null;
    reconnectDelayMs: number;
    statusUpdateApplies: boolean;
    offersBuiltinWebSearch: boolean;
    webSearchModeFor: WebSearchMode;
    paramControls: ParamControl[];
    turnParams: TurnParams;
}

interface Answers extends FunctionResults {
    apply: SurfaceOutput;
    tree: TreeRow[];
}

const encoder = new TextEncoder();
const decoder = new TextDecoder();
let loading: Promise<void> | null = null;
let loaded: SurfaceExports | null = null;

/**
 * Loads `surface.wasm` once. Everything else exported here throws until the
 * returned promise has resolved.
 */
export function loadSurface(): Promise<void> {
    loading ??= instantiate();
    return loading;
}

/** View state of one open session, held by `surface.wasm` until `destroy`. */
export class SessionSurfaceHandle {
    readonly #id: number;

    constructor(sessionId: string) {
        this.#id = write(sessionId).create();
    }

    /**
     * Applies `input` at `nowMs`, milliseconds since the Unix epoch, and
     * returns what changed and what the client does next.
     */
    apply(input: SurfaceInput, nowMs: number): SurfaceOutput {
        return read("apply", write({ input, nowMs }).apply(this.#id));
    }

    /**
     * The rows of the session tree, without messages the engine has not
     * settled.
     */
    tree(): TreeRow[] {
        return read("tree", surfaceExports().tree(this.#id));
    }

    /** Frees the session; `apply` and `tree` throw afterwards. */
    destroy(): void {
        surfaceExports().destroy(this.#id);
    }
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
    return evaluate("pickModel", { providers, lastUsed, stored });
}

/** The wait before a watch reconnects after `attempt` failures in a row. */
export function reconnectDelayMs(attempt: number): number {
    return evaluate("reconnectDelayMs", { attempt });
}

/**
 * Whether `incoming` is newer than the last status applied to its session,
 * whose `updatedAt` is `existingUpdatedAt`, absent before the first.
 */
export function statusUpdateApplies(
    existingUpdatedAt: number | undefined,
    incoming: SessionStatus,
): boolean {
    return evaluate("statusUpdateApplies", { existingUpdatedAt, incoming });
}

/** Whether a model mounts the web search its vendor offers under `apiFormat`. */
export function offersBuiltinWebSearch(
    apiFormat: ApiFormat,
    capabilities: ModelCapabilities,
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
    capabilities: ModelCapabilities,
    specs: readonly ParamSpec[],
): WebSearchMode {
    return evaluate("webSearchModeFor", {
        chosen,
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

async function instantiate(): Promise<void> {
    const instance = await initSurface();
    // oxlint-disable-next-line typescript/no-unsafe-type-assertion -- gen-wire.ts builds the module from the wasm.rs that SurfaceExports mirrors
    loaded = instance.exports as unknown as SurfaceExports;
}

function surfaceExports(): SurfaceExports {
    if (loaded === null) {
        throw new Error("surface.wasm is not loaded");
    }
    return loaded;
}

function evaluate<Method extends keyof FunctionResults>(
    method: Method,
    params: object,
): FunctionResults[Method] {
    return read(method, write({ method, params }).evaluate());
}

/** Writes `value` as the input of the export called next. */
function write(value: unknown): SurfaceExports {
    const surface = surfaceExports();
    const bytes = encoder.encode(JSON.stringify(value));
    // The memory may grow in `reserve`, which detaches the buffer it had before.
    const start = surface.reserve(bytes.length);
    new Uint8Array(surface.memory.buffer, start, bytes.length).set(bytes);
    return surface;
}

/** Reads the answer of `length` bytes that `name` left in the output. */
function read<Name extends keyof Answers>(
    name: Name,
    length: number,
): Answers[Name] {
    if (length === 0) {
        throw new Error(`surface.wasm rejected the input of ${name}`);
    }
    const { memory, output } = surfaceExports();
    const bytes = new Uint8Array(memory.buffer, output(), length);
    // oxlint-disable-next-line typescript/no-unsafe-type-assertion -- wasm.rs answers each name with the type Answers declares
    return JSON.parse(decoder.decode(bytes)) as Answers[Name];
}
