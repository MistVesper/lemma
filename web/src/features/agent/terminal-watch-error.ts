import type { ClientFailure } from "@/rpc/errors";

/**
 * Whether a failed `watchSession` stream ends the watch: a closed channel or an
 * internal error can clear on a reconnect, while every other answer of the
 * engine would stay the same.
 */
export function isTerminalWatchFailure({ reason }: ClientFailure): boolean {
    return (
        reason !== "internal" &&
        reason !== "engineDisconnected" &&
        reason !== "requestTimeout"
    );
}
