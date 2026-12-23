import type { ClientFailure } from "@/rpc/errors";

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
    failure: ClientFailure | undefined,
): readonly FailureAction[] {
    switch (failure?.reason) {
        case "context_limit":
            return ["newSession", "switchModel"];
        case "model_not_found":
        case "quota_exhausted":
            return ["switchModel"];
        case "endpoint_mismatch":
        case "api_key_invalid":
        case "provider_denied":
            return ["openProviderSettings"];
        case "rate_limited":
        case "rate_or_quota":
        case "provider_timeout":
        case "reply_interrupted":
            return ["retry"];
        case "provider_unreachable":
            return ["retry", "openProviderSettings"];
        case "provider_failure":
            return ["retry", "switchModel"];
        default:
            return [];
    }
}
