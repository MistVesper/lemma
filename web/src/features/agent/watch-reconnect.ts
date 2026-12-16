import type {
    SessionEvent,
    TurnOutcome,
    WatchSessionResponse,
} from "@/gen/lemma/v1/agent_pb";
import { abortableDelay } from "@/store/abortable-delay";

const MAX_RESUME = 3;
const RETRY_BASE_MS = 500;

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
    onFailed: (cause: unknown) => void;
    onReconnecting: (reconnecting: boolean) => void;
}

/**
 * Consumes a batched `WatchSession` stream, tracking `(afterSeq, epoch)` across
 * transport drops. A `reset` frame, or a stream that ends without any frame,
 * reloads the session and watches the run again from its first event while a
 * turn still runs.
 */
export async function consumeWatchWithReconnect(
    h: WatchReconnectHandlers,
): Promise<void> {
    const cursor = {
        afterSeq: 0n,
        epoch: 0n,
        restart: false,
        sawFrame: false,
        reconnecting: false,
        lastOutcome: undefined as TurnOutcome | undefined,
    };

    const setReconnecting = (reconnecting: boolean) => {
        if (cursor.reconnecting !== reconnecting) {
            cursor.reconnecting = reconnecting;
            h.onReconnecting(reconnecting);
        }
    };

    const attempt = async (resumes: number): Promise<void> => {
        let activeResumes = resumes;
        try {
            if (cursor.restart) {
                const running = await h.onRestart();
                cursor.restart = false;
                if (!running) {
                    h.onEnd(cursor.lastOutcome);
                    return;
                }
            }
            for await (const frame of h.openStream(
                cursor.afterSeq,
                cursor.epoch,
            )) {
                cursor.sawFrame = true;
                activeResumes = 0;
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
            setReconnecting(false);
            if (cursor.restart || !cursor.sawFrame) {
                cursor.restart = true;
                cursor.afterSeq = 0n;
                cursor.epoch = 0n;
                await attempt(0);
                return;
            }
            h.onEnd(cursor.lastOutcome);
        } catch (cause) {
            setReconnecting(false);
            if (h.signal.aborted) {
                h.onAborted();
                return;
            }
            const next = activeResumes + 1;
            if (next > MAX_RESUME) {
                h.onFailed(cause);
                return;
            }
            setReconnecting(true);
            const waited = await abortableDelay(RETRY_BASE_MS * next, h.signal);
            if (!waited) {
                setReconnecting(false);
                h.onAborted();
                return;
            }
            await attempt(next);
        }
    };

    await attempt(0);
}
