import type { ClientFailure } from "@/gen/surface/ClientFailure";

/** A request that failed with `failure`. */
export class RpcError extends Error {
    override readonly name = "RpcError";
    readonly failure: ClientFailure;

    constructor(failure: ClientFailure) {
        super(JSON.stringify(failure));
        this.failure = failure;
    }
}

/** The failure of a request whose channel to the engine closed. */
export const ENGINE_DISCONNECTED: ClientFailure = {
    case: "engineDisconnected",
};

const REQUEST_TIMEOUT: ClientFailure = { case: "requestTimeout" };

/** The failure a request ended with, or undefined when the client cancelled it. */
export function toFailure(cause: unknown): ClientFailure | undefined {
    if (cause instanceof RpcError) {
        return cause.failure;
    }
    if (cause instanceof DOMException && cause.name === "AbortError") {
        return undefined;
    }
    if (cause instanceof DOMException && cause.name === "TimeoutError") {
        return REQUEST_TIMEOUT;
    }
    const detail = cause instanceof Error ? cause.message : String(cause);
    return { case: "answered", value: { reason: "internal", detail } };
}
