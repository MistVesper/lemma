import type { SessionEvent } from "@/gen/lemma/v1/agent_pb";

const MAX_RESUME = 3;

export interface WatchReconnectHandlers {
    signal: AbortSignal;
    openStream: (
        afterSeq: bigint,
    ) => AsyncIterable<{ event?: SessionEvent | undefined }>;
    applyEvent: (event?: SessionEvent) => void;
    onAborted: () => void;
    onFailed: (cause: unknown) => void;
    onReconnecting: (offset: number | null) => void;
}

/**
 * Consumes a `WatchSession` event stream, reconnecting from `lastSeq` up to
 * `MAX_RESUME` times on transport drops.
 */
export async function consumeWatchWithReconnect(
    h: WatchReconnectHandlers,
): Promise<void> {
    let lastSeq = 0n;
    let reconnecting = false;
    const clear = () => {
        if (reconnecting) {
            reconnecting = false;
            h.onReconnecting(null);
        }
    };
    const attempt = async (resumes: number): Promise<void> => {
        try {
            for await (const res of h.openStream(lastSeq)) {
                clear();
                if (res.event !== undefined) {
                    lastSeq = res.event.seq;
                }
                h.applyEvent(res.event);
            }
            clear();
        } catch (cause) {
            clear();
            if (h.signal.aborted) {
                h.onAborted();
                return;
            }
            const next = resumes + 1;
            if (next > MAX_RESUME) {
                h.onFailed(cause);
                return;
            }
            reconnecting = true;
            h.onReconnecting(Number(lastSeq));
            const delay = Promise.withResolvers<undefined>();
            setTimeout(() => delay.resolve(undefined), 500 * next);
            await delay.promise;
            await attempt(next);
        }
    };
    await attempt(0);
}
