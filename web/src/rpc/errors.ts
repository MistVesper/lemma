import { create } from "@bufbuild/protobuf";
import { Code, ConnectError } from "@connectrpc/connect";

import {
    FailureSchema,
    Internal_Reason,
    Unavailable_Reason,
} from "@/gen/lemma/v1/errors_pb";
import type { Failure } from "@/gen/lemma/v1/errors_pb";

/**
 * The failure a request answered with, or undefined when the request was
 * canceled; a failure the client infers from the transport carries no detail.
 */
export function toFailure(cause: unknown): Failure | undefined {
    if (cause instanceof ConnectError) {
        const failure = cause.findDetails(FailureSchema).at(0);
        if (failure !== undefined) {
            return failure;
        }
        if (cause.code === Code.Canceled) {
            return undefined;
        }
        if (cause.code === Code.Unavailable) {
            return unavailableFailure(Unavailable_Reason.ENGINE_DISCONNECTED);
        }
        if (cause.code === Code.Unknown && cause.cause instanceof TypeError) {
            return unavailableFailure(Unavailable_Reason.ENGINE_DISCONNECTED);
        }
        if (cause.code === Code.DeadlineExceeded) {
            return unavailableFailure(Unavailable_Reason.REQUEST_TIMEOUT);
        }
        return internalFailure(cause.rawMessage);
    }
    return internalFailure(
        cause instanceof Error ? cause.message : String(cause),
    );
}

function unavailableFailure(reason: Unavailable_Reason): Failure {
    return create(FailureSchema, {
        kind: { case: "unavailable", value: { reason } },
    });
}

function internalFailure(detail: string): Failure {
    return create(FailureSchema, {
        kind: { case: "internal", value: { reason: Internal_Reason.GENERAL } },
        detail,
    });
}
