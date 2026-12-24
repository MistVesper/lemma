import type { FailureReason } from "@/gen/wire/FailureReason";
import type { Reply } from "@/gen/wire/Reply";
import type { Request } from "@/gen/wire/Request";
import type { Session } from "@/gen/wire/Session";
import type { SessionFrame } from "@/gen/wire/SessionFrame";
import type { SessionListFrame } from "@/gen/wire/SessionListFrame";
import { RpcError } from "@/rpc/errors";

import { wireSessionListFrame } from "./wire";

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
export interface FrameSource<Frame = SessionFrame> {
    push: (...frames: Frame[]) => void;
    end: () => void;
    fail: (error: Error) => void;
    /** The frames, ending with an `AbortError` once `signal` aborts. */
    watch: (signal: AbortSignal) => AsyncIterable<Frame>;
}

type Step<Frame> = { frame: Frame } | { error: Error } | { end: true };

export const frameSource = <Frame = SessionFrame>(): FrameSource<Frame> => {
    const steps: Step<Frame>[] = [];
    let arrival = Promise.withResolvers<null>();
    const add = (step: Step<Frame>) => {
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

/** A `WatchSessions` that lists `sessions` and stays open. */
export const listing =
    (...sessions: Session[]): FrameSource<SessionListFrame>["watch"] =>
    (signal) => {
        const source = frameSource<SessionListFrame>();
        source.push(wireSessionListFrame(sessions, { reset: true }));
        return source.watch(signal);
    };
