import type { FailureReason } from "@/gen/wire/FailureReason";
import type { Reply } from "@/gen/wire/Reply";
import type { Request } from "@/gen/wire/Request";
import type { SessionFrame } from "@/gen/wire/SessionFrame";
import type { SessionStatus } from "@/gen/wire/SessionStatus";
import { RpcError } from "@/rpc/errors";

type Answer = (params: never) => Promise<unknown>;

/**
 * An `agentClient.execute` that answers each request with the function of its
 * method in `answers`.
 */
export const executeWith =
    (answers: Partial<Record<Request["method"], Answer>>) =>
    async (request: Request): Promise<Reply> => {
        const answer = answers[request.method];
        if (answer === undefined) {
            throw new TypeError(`unexpected ${request.method}`);
        }
        const params = "params" in request ? request.params : undefined;
        // oxlint-disable-next-line typescript/no-unsafe-type-assertion -- the mock of a method takes its params
        const value = await answer(params as never);
        // oxlint-disable-next-line typescript/no-unsafe-type-assertion -- the mock of a method returns the value of its reply
        return { case: request.method, value } as Reply;
    };

/** The error of a request the engine answered with `reason`. */
export const rpcFailure = (reason: FailureReason, detail = ""): RpcError =>
    new RpcError({ case: "answered", value: { reason, detail } });

/** A watch whose frames the test sends one by one. */
export interface FrameSource {
    push: (...frames: SessionFrame[]) => void;
    end: () => void;
    fail: (error: Error) => void;
    /** The frames, ending with an `AbortError` once `signal` aborts. */
    watch: (signal: AbortSignal) => AsyncIterable<SessionFrame>;
}

type Step = { frame: SessionFrame } | { error: Error } | { end: true };

export const frameSource = (): FrameSource => {
    const steps: Step[] = [];
    let arrival = Promise.withResolvers<null>();
    const add = (step: Step) => {
        steps.push(step);
        arrival.resolve(null);
    };
    return {
        push: (...frames) => {
            for (const frame of frames) {
                add({ frame });
            }
        },
        end: () => add({ end: true }),
        fail: (error) => add({ error }),
        watch: async function* watch(signal) {
            signal.addEventListener("abort", () =>
                add({ error: new DOMException("aborted", "AbortError") }),
            );
            for (;;) {
                // oxlint-disable-next-line no-await-in-loop -- frames arrive one after another
                await arrival.promise;
                const step = steps.shift();
                if (step === undefined) {
                    arrival = Promise.withResolvers();
                    continue;
                }
                if ("error" in step) {
                    throw step.error;
                }
                if ("end" in step) {
                    return;
                }
                yield step.frame;
            }
        },
    };
};

/** A status watch that delivers nothing until `signal` aborts. */
export const idleStatuses = async function* idleStatuses(
    signal: AbortSignal,
): AsyncGenerator<SessionStatus[]> {
    const aborted = Promise.withResolvers<undefined>();
    signal.addEventListener("abort", () => aborted.resolve(undefined));
    await aborted.promise;
    yield* [];
};
