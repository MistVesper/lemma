import type {
    SessionEvent,
    TurnOutcome,
    WatchSessionResponse,
} from "@/gen/lemma/v1/agent_pb";
import type { Failure } from "@/gen/lemma/v1/errors_pb";
import { toFailure } from "@/rpc/errors";
import { abortableDelay } from "@/store/abortable-delay";
import { reconnectDelayMs } from "@/store/reconnect-delay";

import { isTerminalWatchFailure } from "./terminal-watch-error";

export interface WatchReconnectHandlers {
    signal: AbortSignal;
    openStream: (
        afterSeq: bigint,
        epoch: bigint,
    ) => AsyncIterable<WatchSessionResponse>;
    applyBatch: (events: readonly SessionEvent[]) => void;
    /**
     * Reloads the session after a `reset` frame or a stream that ended without
     * any frame; resolves true when a turn still runs, so the watch starts over
     * from the first event of the run.
     */
    onRestart: () => Promise<boolean>;
    /** The watch ended; `lastOutcome` is the latest outcome a frame carried. */
    onEnd: (lastOutcome: TurnOutcome | undefined) => void;
    onAborted: () => void;
    /** The engine refused the watch; `failure` is what it answered with. */
    onFailed: (failure: Failure) => void;
    onReconnecting: (reconnecting: boolean) => void;
}

/**
 * Consumes a batched `WatchSession` stream, tracking `(afterSeq, epoch)` across
 * transport drops. While the watch is active, every stream that throws and
 * every stream that ends without any frame reconnects after a delay that grows
 * with each consecutive failure and resets once a frame arrives; a failure only
 * a reconnect can clear keeps retrying, and every other failure ends the watch.
 * A `reset` frame, or a stream that ended without any frame, reloads the
 * session and watches the run again from its first event while a turn still
 * runs.
 */
export async function consumeWatchWithReconnect(
    h: WatchReconnectHandlers,
): Promise<void> {
    const cursor = {
        afterSeq: 0n,
        epoch: 0n,
        restart: false,
        reconnecting: false,
        lastOutcome: undefined as TurnOutcome | undefined,
    };
    let failures = 0;

    const setReconnecting = (reconnecting: boolean) => {
        if (cursor.reconnecting !== reconnecting) {
            cursor.reconnecting = reconnecting;
            h.onReconnecting(reconnecting);
        }
    };

    for (;;) {
        try {
            if (cursor.restart) {
                // oxlint-disable-next-line no-await-in-loop -- a reconnect reloads the session before it opens the next stream
                const running = await h.onRestart();
                cursor.restart = false;
                if (!running) {
                    setReconnecting(false);
                    h.onEnd(cursor.lastOutcome);
                    return;
                }
            }
            let sawFrame = false;
            // oxlint-disable-next-line no-await-in-loop -- the watch consumes one stream before it reconnects
            for await (const frame of h.openStream(
                cursor.afterSeq,
                cursor.epoch,
            )) {
                sawFrame = true;
                failures = 0;
                setReconnecting(false);
                if (frame.epoch !== 0n) {
                    cursor.epoch = frame.epoch;
                }
                if (frame.lastOutcome !== undefined) {
                    cursor.lastOutcome = frame.lastOutcome;
                }
                if (frame.reset) {
                    cursor.restart = true;
                    break;
                }
                const last = frame.events.at(-1);
                if (last !== undefined) {
                    cursor.afterSeq = last.seq;
                    h.applyBatch(frame.events);
                }
            }
            if (cursor.restart) {
                cursor.afterSeq = 0n;
                cursor.epoch = 0n;
                continue;
            }
            if (sawFrame) {
                setReconnecting(false);
                h.onEnd(cursor.lastOutcome);
                return;
            }
            cursor.restart = true;
            cursor.afterSeq = 0n;
            cursor.epoch = 0n;
        } catch (cause) {
            if (h.signal.aborted) {
                setReconnecting(false);
                h.onAborted();
                return;
            }
            const failure = toFailure(cause);
            if (failure === undefined) {
                setReconnecting(false);
                h.onAborted();
                return;
            }
            if (isTerminalWatchFailure(failure)) {
                setReconnecting(false);
                h.onFailed(failure);
                return;
            }
        }
        failures += 1;
        setReconnecting(true);
        // oxlint-disable-next-line no-await-in-loop -- the watch waits out the backoff before its next attempt
        const waited = await abortableDelay(
            reconnectDelayMs(failures),
            h.signal,
        );
        if (!waited) {
            setReconnecting(false);
            h.onAborted();
            return;
        }
    }
}
