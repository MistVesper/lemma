import initSurface from "@/gen/surface.wasm?init";
import type { ListedSession } from "@/gen/surface/ListedSession";
import type { SurfaceFunction } from "@/gen/surface/SurfaceFunction";
import type { SurfaceFunctionResult } from "@/gen/surface/SurfaceFunctionResult";
import type { SurfaceOutput } from "@/gen/surface/SurfaceOutput";
import type { TreeRow } from "@/gen/surface/TreeRow";

/** The exports of `surface.wasm`, which `lemma-surface` defines in `wasm.rs`. */
interface SurfaceExports {
    readonly memory: WebAssembly.Memory;
    reserve: (length: number) => number;
    output: () => number;
    create: () => number;
    destroy: (id: number) => void;
    apply: (id: number) => number;
    tree: (id: number) => number;
    create_list: () => number;
    destroy_list: (id: number) => void;
    apply_list: (id: number) => number;
    select_list: (id: number) => number;
    evaluate: () => number;
}

type ReadonlyInput<T> = T extends readonly (infer Item)[]
    ? readonly ReadonlyInput<Item>[]
    : T extends object
      ? { readonly [Key in keyof T]: ReadonlyInput<T[Key]> }
      : T;

type ResultOf<M extends SurfaceFunction["method"]> = Extract<
    SurfaceFunctionResult,
    { case: M }
>["value"];

interface Answers {
    apply: SurfaceOutput;
    tree: TreeRow[];
    apply_list: ListedSession[];
    select_list: ListedSession[];
}

const encoder = new TextEncoder();
const decoder = new TextDecoder();
let loading: Promise<void> | null = null;
let loaded: SurfaceExports | null = null;

/** Loads `surface.wasm` once; other exports throw until it resolves. */
export function loadSurface(): Promise<void> {
    loading ??= (async () => {
        const instance = await initSurface();
        // oxlint-disable-next-line typescript/no-unsafe-type-assertion -- gen-wire.ts builds the module from the wasm.rs that SurfaceExports mirrors
        loaded = instance.exports as unknown as SurfaceExports;
    })();
    return loading;
}

/** The exports of the loaded module. */
export function surfaceExports(): SurfaceExports {
    if (loaded === null) {
        throw new Error("surface.wasm is not loaded");
    }
    return loaded;
}

/** Evaluates stateless function `method` with `params`. */
export function evaluate<Method extends SurfaceFunction["method"]>(
    method: Method,
    params: ReadonlyInput<
        Extract<SurfaceFunction, { method: Method }>["params"]
    >,
): ResultOf<Method> {
    // oxlint-disable-next-line typescript/no-unsafe-type-assertion -- wasm.rs answers evaluate with a SurfaceFunctionResult
    const result = readJson(
        method,
        write({ method, params }).evaluate(),
    ) as SurfaceFunctionResult;
    if (result.case !== method) {
        throw new Error(`surface.wasm answered ${method} with ${result.case}`);
    }
    // oxlint-disable-next-line typescript/no-unsafe-type-assertion -- result.case matches method
    return result.value as ResultOf<Method>;
}

/** Writes `value` as the input of the export called next. */
export function write(value: unknown): SurfaceExports {
    const surface = surfaceExports();
    const bytes = encoder.encode(JSON.stringify(value));
    // The memory may grow in `reserve`, which detaches the buffer it had before.
    const start = surface.reserve(bytes.length);
    new Uint8Array(surface.memory.buffer, start, bytes.length).set(bytes);
    return surface;
}

/** Reads the answer of `length` bytes that `name` left in the output. */
export function read<Name extends keyof Answers>(
    name: Name,
    length: number,
): Answers[Name] {
    // oxlint-disable-next-line typescript/no-unsafe-type-assertion -- wasm.rs answers each name with the type Answers declares
    return readJson(name, length) as Answers[Name];
}

function readJson(label: string, length: number): unknown {
    if (length === 0) {
        throw new Error(`surface.wasm rejected the input of ${label}`);
    }
    const { memory, output } = surfaceExports();
    const bytes = new Uint8Array(memory.buffer, output(), length);
    return JSON.parse(decoder.decode(bytes));
}
