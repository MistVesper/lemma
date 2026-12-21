import {
    FailedPrecondition_Reason,
    InvalidArgument_Reason,
    NotFound_Resource,
    ResourceExhausted_Reason,
    Unavailable_Reason,
} from "@/gen/lemma/v1/errors_pb";
import type { Failure } from "@/gen/lemma/v1/errors_pb";

/** What a failed reply offers beside its details. */
export type FailureAction =
    | "newSession"
    | "openProviderSettings"
    | "retry"
    | "switchModel";

/**
 * The actions a failed reply offers, in the order its card shows them; a
 * failure no row of the action table names offers none.
 */
export function failureActions(
    failure: Failure | undefined,
): readonly FailureAction[] {
    const kind = failure?.kind;
    switch (kind?.case) {
        case "invalidArgument":
            return invalidArgumentActions(kind.value.reason);
        case "notFound":
            return notFoundActions(kind.value.resource);
        case "failedPrecondition":
            return failedPreconditionActions(kind.value.reason);
        case "unauthenticated":
        case "permissionDenied":
            return ["openProviderSettings"];
        case "resourceExhausted":
            return resourceExhaustedActions(kind.value.reason);
        case "unavailable":
            return unavailableActions(kind.value.reason);
        case "dataLoss":
        case "internal":
        case undefined:
            return [];
    }
}

function invalidArgumentActions(
    reason: InvalidArgument_Reason,
): readonly FailureAction[] {
    switch (reason) {
        case InvalidArgument_Reason.CONTEXT_LIMIT:
            return ["newSession", "switchModel"];
        case InvalidArgument_Reason.UNSPECIFIED:
        case InvalidArgument_Reason.FIELD:
        case InvalidArgument_Reason.PROVIDER_REJECTED:
            return [];
        default:
            return unknownActions(reason);
    }
}

function notFoundActions(
    resource: NotFound_Resource,
): readonly FailureAction[] {
    switch (resource) {
        case NotFound_Resource.MODEL:
            return ["switchModel"];
        case NotFound_Resource.UNSPECIFIED:
        case NotFound_Resource.SESSION:
        case NotFound_Resource.PROVIDER:
        case NotFound_Resource.MESSAGE:
        case NotFound_Resource.DIRECTORY:
            return [];
        default:
            return unknownActions(resource);
    }
}

function failedPreconditionActions(
    reason: FailedPrecondition_Reason,
): readonly FailureAction[] {
    switch (reason) {
        case FailedPrecondition_Reason.ENDPOINT_MISMATCH:
            return ["openProviderSettings"];
        case FailedPrecondition_Reason.UNSPECIFIED:
        case FailedPrecondition_Reason.SESSION_BUSY:
        case FailedPrecondition_Reason.API_KEY_REQUIRED:
            return [];
        default:
            return unknownActions(reason);
    }
}

function resourceExhaustedActions(
    reason: ResourceExhausted_Reason,
): readonly FailureAction[] {
    switch (reason) {
        case ResourceExhausted_Reason.RATE_LIMITED:
        case ResourceExhausted_Reason.RATE_OR_QUOTA:
            return ["retry"];
        case ResourceExhausted_Reason.QUOTA_EXHAUSTED:
            return ["switchModel"];
        case ResourceExhausted_Reason.UNSPECIFIED:
            return [];
        default:
            return unknownActions(reason);
    }
}

function unavailableActions(
    reason: Unavailable_Reason,
): readonly FailureAction[] {
    switch (reason) {
        case Unavailable_Reason.PROVIDER_UNREACHABLE:
            return ["retry", "openProviderSettings"];
        case Unavailable_Reason.PROVIDER_FAILURE:
            return ["retry", "switchModel"];
        case Unavailable_Reason.PROVIDER_TIMEOUT:
        case Unavailable_Reason.REPLY_INTERRUPTED:
            return ["retry"];
        case Unavailable_Reason.UNSPECIFIED:
        case Unavailable_Reason.ENGINE_DISCONNECTED:
        case Unavailable_Reason.REQUEST_TIMEOUT:
            return [];
        default:
            return unknownActions(reason);
    }
}

/** The actions of a value no member of its enum names: none. */
function unknownActions(_value: never): readonly FailureAction[] {
    return [];
}
