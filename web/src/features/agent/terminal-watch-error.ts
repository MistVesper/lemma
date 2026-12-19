import type { Failure } from "@/gen/lemma/v1/errors_pb";

/**
 * Whether a failed `WatchSession` stream ends the watch: only a transport drop
 * or an internal error can clear on a reconnect, so every other failure would
 * meet the same answer.
 */
export function isTerminalWatchFailure(failure: Failure): boolean {
    const kind = failure.kind.case;
    return kind !== "unavailable" && kind !== "internal";
}
