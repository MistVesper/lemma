import { Code, ConnectError } from "@connectrpc/connect";

const REFUSED_CODES: ReadonlySet<Code> = new Set([
    Code.NotFound,
    Code.InvalidArgument,
    Code.FailedPrecondition,
    Code.PermissionDenied,
    Code.Unauthenticated,
]);

/**
 * Whether a failed `WatchSession` stream ends the watch: the engine refused the
 * request, so every reconnect would meet the same refusal.
 */
export function isTerminalWatchError(cause: unknown): boolean {
    return cause instanceof ConnectError && REFUSED_CODES.has(cause.code);
}
