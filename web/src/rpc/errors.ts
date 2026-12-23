import type { Failure } from "@/gen/wire/Failure";
import type { FailureReason } from "@/gen/wire/FailureReason";

/** Cause of a {@link ClientFailure}: the engine's, or one only a client detects. */
export type ClientFailureReason =
    | FailureReason
    | "engineDisconnected"
    | "requestTimeout";

/** Why a request failed, as the engine answered or as the client found. */
export interface ClientFailure extends Pick<Failure, "detail"> {
    reason: ClientFailureReason;
}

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
    reason: "engineDisconnected",
    detail: "",
};

const REQUEST_TIMEOUT: ClientFailure = { reason: "requestTimeout", detail: "" };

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
    return {
        reason: "internal",
        detail: cause instanceof Error ? cause.message : String(cause),
    };
}
