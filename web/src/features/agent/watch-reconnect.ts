import type {
    SessionEvent,
    TurnOutcome,
    WatchSessionResponse,
} from "@/gen/lemma/v1/agent_pb";

import type { UiMessage } from "./ui-message";

const MAX_RESUME = 3;
const RETRY_BASE_MS = 500;

export type SettledTurnOutcomeKind = Extract<
    TurnOutcome["kind"],
    { case: string }
>;

export interface WatchReconnectHandlers {
    signal: AbortSignal;
    openStream: (
        afterSeq: bigint,
        epoch: bigint,
    ) => AsyncIterable<WatchSessionResponse>;
    applyBatch: (events: readonly SessionEvent[]) => void;
    onReset: () => Promise<void>;
    onTerminalOutcome: (kind: SettledTurnOutcomeKind) => void;
    onEmptyEnd?: (() => Promise<void>) | undefined;
    onAborted: () => void;
    onFailed: (cause: unknown) => void;
    onReconnecting: (reconnecting: boolean) => void;
}

/**
 * Consumes a batched `WatchSession` stream, tracking `(afterSeq, epoch)` across
 * transport drops, handling ring-buffer `reset` frames, and inspecting
 * `lastOutcome` if the stream ends without an explicit terminal event.
 */
export async function consumeWatchWithReconnect(
    h: WatchReconnectHandlers,
): Promise<void> {
    const cursor = {
        afterSeq: 0n,
        epoch: 0n,
        reconnecting: false,
        sawTerminal: false,
        sawFrame: false,
        latestOutcome: undefined as TurnOutcome | undefined,
    };

    const clearReconnecting = () => {
        if (cursor.reconnecting) {
            cursor.reconnecting = false;
            h.onReconnecting(false);
        }
    };

    const attempt = async (resumes: number): Promise<void> => {
        let activeResumes = resumes;
        try {
            for await (const frame of h.openStream(
                cursor.afterSeq,
                cursor.epoch,
            )) {
                cursor.sawFrame = true;
                activeResumes = 0;
                clearReconnecting();
                if (frame.epoch !== 0n) {
                    cursor.epoch = frame.epoch;
                }
                if (frame.lastOutcome !== undefined) {
                    cursor.latestOutcome = frame.lastOutcome;
                }
                if (frame.reset) {
                    cursor.afterSeq = 0n;
                    await h.onReset();
                }
                const last = frame.events.at(-1);
                if (last !== undefined) {
                    if (last.seq > cursor.afterSeq) {
                        cursor.afterSeq = last.seq;
                    }
                    if (frame.events.some(isTerminalEvent)) {
                        cursor.sawTerminal = true;
                    }
                    h.applyBatch(frame.events);
                }
            }
            clearReconnecting();
            if (!cursor.sawTerminal) {
                if (cursor.latestOutcome?.kind.case !== undefined) {
                    h.onTerminalOutcome(cursor.latestOutcome.kind);
                } else if (!cursor.sawFrame) {
                    await h.onEmptyEnd?.();
                }
            }
        } catch (cause) {
            clearReconnecting();
            if (h.signal.aborted) {
                h.onAborted();
                return;
            }
            const next = activeResumes + 1;
            if (next > MAX_RESUME) {
                h.onFailed(cause);
                return;
            }
            cursor.reconnecting = true;
            h.onReconnecting(true);
            const waited = await abortableDelay(RETRY_BASE_MS * next, h.signal);
            if (!waited) {
                clearReconnecting();
                h.onAborted();
                return;
            }
            await attempt(next);
        }
    };

    await attempt(0);
}

/**
 * Settles `outcome` and `reducer` from a trailing
 * `WatchSessionResponse.lastOutcome`.
 */
export function applyTerminalOutcome(
    kind: SettledTurnOutcomeKind,
    outcome: { status: "done" | "error" | "aborted" },
    reducer: { updateCurrent: (patch: Partial<UiMessage>) => void },
): void {
    switch (kind.case) {
        case "error":
            outcome.status = "error";
            reducer.updateCurrent({
                status: "error",
                error:
                    kind.value.message === "" ? undefined : kind.value.message,
            });
            break;
        case "aborted":
            outcome.status = "aborted";
            reducer.updateCurrent({ status: "aborted" });
            break;
        case "done":
            outcome.status = "done";
            reducer.updateCurrent({ status: "done" });
            break;
    }
}

function isTerminalEvent(event: SessionEvent): boolean {
    const kind = event.kind.case;
    return (
        kind === "turnDone" || kind === "turnAborted" || kind === "turnError"
    );
}

function abortableDelay(ms: number, signal: AbortSignal): Promise<boolean> {
    return new Promise((resolve) => {
        const onAbort = () => {
            clearTimeout(timer);
            resolve(false);
        };
        const timer = setTimeout(() => {
            signal.removeEventListener("abort", onAbort);
            resolve(true);
        }, ms);
        signal.addEventListener("abort", onAbort, { once: true });
    });
}
