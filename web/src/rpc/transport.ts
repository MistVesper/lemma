import type { ClientFailure } from "@/gen/surface/ClientFailure";
import type { ClientFrame } from "@/gen/wire/ClientFrame";
import type { Failure } from "@/gen/wire/Failure";
import type { Reply } from "@/gen/wire/Reply";
import type { Request } from "@/gen/wire/Request";
import type { ServerFrame } from "@/gen/wire/ServerFrame";
import type { WatchFrame } from "@/gen/wire/WatchFrame";
import type { WatchRequest } from "@/gen/wire/WatchRequest";
import type { PlatformAdapter } from "@/platform/types";

import { ENGINE_DISCONNECTED, RpcError } from "./errors";

/** The value of the `Reply` or `WatchFrame` variant called `Name`. */
type ValueOf<Union, Name> =
    Extract<Union, { case: Name }> extends { value: infer Value }
        ? Value
        : undefined;

type Answer = ServerFrame | { failure: ClientFailure };

interface Connection {
    receivers: Map<number, (answer: Answer) => void>;
    send: (frame: ClientFrame) => void;
}

/** One call or watch in flight. */
interface Exchange {
    /** The next answer; rejects with its failure or the reason of an abort. */
    next: () => Promise<Exclude<ServerFrame, { error: Failure }>>;
    /** Asks for another batch of a watch that has not ended. */
    pull: () => void;
    /** Cancels the call or watch in the engine unless it has ended. */
    close: () => void;
}

/** The calls and watches of one client over one engine channel at a time. */
export interface Transport {
    /**
     * Sends `request` once and returns the engine's reply; aborting `signal`
     * cancels it in the engine.
     */
    execute: (request: Request, signal?: AbortSignal) => Promise<Reply>;
    /** The value of the reply {@link Transport.execute} returns. */
    call: <Method extends Request["method"]>(
        request: Extract<Request, { method: Method }>,
        signal?: AbortSignal,
    ) => Promise<ValueOf<Reply, Method>>;
    /**
     * The batches of `request`. The engine prepares each further batch when the
     * consumer asks for it; leaving the loop or aborting `signal` cancels the
     * watch.
     */
    watch: <Method extends WatchRequest["method"]>(
        request: Extract<WatchRequest, { method: Method }>,
        signal: AbortSignal,
    ) => AsyncGenerator<ValueOf<WatchFrame, Method>, void>;
}

/**
 * A transport over the channels `openChannel` opens: the first request opens
 * one, and so does the first request after a channel closed. A closed channel
 * fails everything in flight on it, and nothing is sent again.
 */
export function createTransport(
    openChannel: PlatformAdapter["openChannel"],
): Transport {
    let connection: Connection | null = null;
    let lastId = 0;

    const connect = (): Connection => {
        const receivers: Connection["receivers"] = new Map();
        const opening = openChannel({
            onLine: (line) => {
                // oxlint-disable-next-line typescript/no-unsafe-type-assertion -- every line of the engine is a ServerFrame
                const frame = JSON.parse(line) as ServerFrame;
                const receive = receivers.get(frame.id);
                if (!("batch" in frame)) {
                    receivers.delete(frame.id);
                }
                receive?.(frame);
            },
            onClose: () => {
                connection = null;
                const pending = [...receivers.values()];
                receivers.clear();
                for (const receive of pending) {
                    receive({ failure: ENGINE_DISCONNECTED });
                }
            },
        });
        return {
            receivers,
            send: (frame) => {
                void opening.then((channel) =>
                    channel.send(JSON.stringify(frame)),
                );
            },
        };
    };

    const start = (
        request: Request | WatchRequest,
        signal: AbortSignal | undefined,
    ): Exchange => {
        signal?.throwIfAborted();
        connection ??= connect();
        const { receivers, send } = connection;
        lastId += 1;
        const id = lastId;
        const queue: Answer[] = [];
        let waiter: ((answer: Answer) => void) | null = null;
        const deliver = (answer: Answer) => {
            if (waiter === null) {
                queue.push(answer);
                return;
            }
            waiter(answer);
            waiter = null;
        };
        const cancel = () => {
            if (receivers.delete(id)) {
                send({ id, cancel: true });
            }
        };
        const abort = () => {
            cancel();
            deliver({ id, end: true });
        };
        receivers.set(id, deliver);
        signal?.addEventListener("abort", abort, { once: true });
        send({ id, ...request });
        return {
            next: async () => {
                let answer = queue.shift();
                if (answer === undefined) {
                    const arrival = Promise.withResolvers<Answer>();
                    waiter = arrival.resolve;
                    answer = await arrival.promise;
                }
                signal?.throwIfAborted();
                if ("failure" in answer) {
                    throw new RpcError(answer.failure);
                }
                if ("error" in answer) {
                    throw new RpcError({
                        case: "answered",
                        value: answer.error,
                    });
                }
                return answer;
            },
            pull: () => {
                if (receivers.has(id)) {
                    send({ id, pull: true });
                }
            },
            close: () => {
                signal?.removeEventListener("abort", abort);
                cancel();
            },
        };
    };

    const execute: Transport["execute"] = async (request, signal) => {
        const exchange = start(request, signal);
        try {
            const answer = await exchange.next();
            if (!("result" in answer)) {
                throw new TypeError(`${request.method} got no reply`);
            }
            return answer.result;
        } finally {
            exchange.close();
        }
    };

    return {
        execute,
        call: async <Method extends Request["method"]>(
            request: Extract<Request, { method: Method }>,
            signal?: AbortSignal,
        ) => valueOf<Reply, Method>(await execute(request, signal)),
        watch: async function* watch<Method extends WatchRequest["method"]>(
            request: Extract<WatchRequest, { method: Method }>,
            signal: AbortSignal,
        ) {
            const exchange = start(request, signal);
            try {
                for (;;) {
                    // oxlint-disable-next-line no-await-in-loop -- each batch answers one pull
                    const answer = await exchange.next();
                    if (!("batch" in answer)) {
                        return;
                    }
                    yield valueOf<WatchFrame, Method>(answer.batch);
                    exchange.pull();
                }
            } finally {
                exchange.close();
            }
        },
    };
}

function valueOf<Union extends { case: string }, Name>(
    variant: Union,
): ValueOf<Union, Name> {
    // oxlint-disable-next-line typescript/no-unsafe-type-assertion -- the engine answers each method with the variant of its name
    return (variant as { value?: unknown }).value as ValueOf<Union, Name>;
}
