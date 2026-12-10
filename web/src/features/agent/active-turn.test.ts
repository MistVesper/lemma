import { create } from "@bufbuild/protobuf";
import { Code, ConnectError } from "@connectrpc/connect";
import { afterEach, describe, expect, it, vi } from "vitest";

import {
    InputDisposition,
    RequestOptionsSchema,
    SessionEventSchema,
    WebSearchMode,
} from "@/gen/lemma/v1/agent_pb";
import type { SessionEvent } from "@/gen/lemma/v1/agent_pb";

import { EMPTY_SESSION_SLICE } from "./active-path";
import type { TurnStoreSlice } from "./active-path";
import { createActiveTurnRunner } from "./active-turn";
import type { TurnTarget } from "./turn-target";
import type { UiMessage } from "./ui-message";

const TARGET: TurnTarget = {
    providerId: "p1",
    model: "m1",
    webSearchMode: WebSearchMode.TOOL,
    options: create(RequestOptionsSchema),
};

async function* stream(
    events: { event?: SessionEvent | undefined }[],
    failure?: Error,
) {
    await Promise.resolve();
    yield* events;
    if (failure !== undefined) {
        throw failure;
    }
}

const turnStartedEvent = (seq: bigint, messageId: string) => ({
    event: create(SessionEventSchema, {
        seq,
        kind: {
            case: "turnStarted",
            value: {
                messageId,
                content: "hello",
                providerId: "p1",
                model: "m1",
            },
        },
    }),
});

const textEvent = (seq: bigint, content = "hi") => ({
    event: create(SessionEventSchema, {
        seq,
        kind: {
            case: "blockDelta",
            value: {
                blockIndex: 0,
                part: { case: "text", value: { content } },
            },
        },
    }),
});

function makeHarness() {
    let slice: TurnStoreSlice = { ...EMPTY_SESSION_SLICE };
    const reconnectingHistory: (number | null)[] = [];
    const sendInput = vi.fn<
        Parameters<typeof createActiveTurnRunner>[0]["sendInput"]
    >(() =>
        Promise.resolve({
            messageId: "u1",
            disposition: InputDisposition.STARTED,
        }),
    );
    const watchSession =
        vi.fn<Parameters<typeof createActiveTurnRunner>[0]["watchSession"]>();
    const abortSession = vi.fn<
        Parameters<typeof createActiveTurnRunner>[0]["abortSession"]
    >(() => Promise.resolve({}));
    const reload = vi.fn<
        Parameters<typeof createActiveTurnRunner>[0]["reload"]
    >(() => Promise.resolve());
    const runner = createActiveTurnRunner({
        patchStore: (patch) => {
            const next = typeof patch === "function" ? patch(slice) : patch;
            if (
                "reconnectingOffset" in next &&
                next.reconnectingOffset !== undefined
            ) {
                reconnectingHistory.push(next.reconnectingOffset);
            }
            slice = { ...slice, ...next };
        },
        sendInput,
        watchSession,
        abortSession,
        reload,
        failedText: () => "network error",
    });

    return {
        runner,
        getSlice: () => slice,
        reconnectingHistory,
        sendInput,
        watchSession,
        abortSession,
        reload,
    };
}

afterEach(() => {
    vi.useRealTimers();
});

describe("createActiveTurnRunner", () => {
    it("sends input, watches session with afterSeq reconnect, and handles turnDone/turnError/turnAborted", async () => {
        vi.useFakeTimers();
        const h = makeHarness();
        h.watchSession
            .mockReturnValueOnce(
                stream(
                    [{}, turnStartedEvent(1n, "u1"), textEvent(2n, "a")],
                    new Error("dropped"),
                ),
            )
            .mockReturnValueOnce(
                stream([
                    textEvent(3n, "b"),
                    {
                        event: create(SessionEventSchema, {
                            seq: 4n,
                            kind: { case: "turnDone", value: {} },
                        }),
                    },
                ]),
            );

        const running = h.runner.send({
            sessionId: "s1",
            treeMessages: [],
            targetParentId: undefined,
            requestParentId: undefined,
            target: TARGET,
            content: "hello",
        });

        await vi.advanceTimersByTimeAsync(500);
        await running;

        expect(h.watchSession).toHaveBeenNthCalledWith(
            1,
            "s1",
            0n,
            expect.any(AbortSignal),
        );
        expect(h.watchSession).toHaveBeenNthCalledWith(
            2,
            "s1",
            2n,
            expect.any(AbortSignal),
        );
        expect(h.reconnectingHistory).toEqual([null, 2, null, null]);
        expect(h.reload).toHaveBeenCalledOnce();

        h.watchSession.mockReturnValueOnce(
            stream([
                {
                    event: create(SessionEventSchema, {
                        seq: 1n,
                        kind: {
                            case: "turnError",
                            value: { message: "bad key" },
                        },
                    }),
                },
            ]),
        );
        await h.runner.send({
            sessionId: "s1",
            treeMessages: [],
            targetParentId: undefined,
            requestParentId: undefined,
            target: TARGET,
            content: "err",
        });

        h.watchSession.mockReturnValueOnce(
            stream([
                {
                    event: create(SessionEventSchema, {
                        seq: 1n,
                        kind: { case: "turnAborted", value: {} },
                    }),
                },
            ]),
        );
        await h.runner.send({
            sessionId: "s1",
            treeMessages: [],
            targetParentId: undefined,
            requestParentId: undefined,
            target: TARGET,
            content: "stop",
        });
    });

    it("handles sendInput failure/abort, max-resume exhaustion, abortSession, and cancel", async () => {
        vi.useFakeTimers();
        const u1: UiMessage = {
            id: "u1",
            role: "user",
            blocks: [{ kind: "text", text: "q" }],
            content: "q",
            thinking: "",
            status: "done",
            providerId: "",
            model: "",
            toolCalls: [],
        };

        const sendFailed = makeHarness();
        sendFailed.sendInput.mockRejectedValueOnce(new Error("busy"));
        await sendFailed.runner.send({
            sessionId: "s1",
            treeMessages: [],
            targetParentId: undefined,
            requestParentId: undefined,
            target: TARGET,
            content: "hi",
        });
        expect(sendFailed.watchSession).not.toHaveBeenCalled();
        expect(sendFailed.getSlice().items.at(-1)).toMatchObject({
            status: "error",
            error: "network error",
        });

        const sendAborted = makeHarness();
        sendAborted.sendInput.mockImplementationOnce((_req, signal) => {
            const wait = Promise.withResolvers<never>();
            signal.addEventListener("abort", () => {
                wait.reject(new ConnectError("canceled", Code.Canceled));
            });
            return wait.promise;
        });
        const pendingSend = sendAborted.runner.send({
            sessionId: "s1",
            treeMessages: [],
            targetParentId: undefined,
            requestParentId: undefined,
            target: TARGET,
            content: "abort early",
        });
        await sendAborted.runner.abort();
        await pendingSend;
        expect(sendAborted.getSlice().items.at(-1)?.status).toBe("aborted");

        const exhausted = makeHarness();
        exhausted.watchSession.mockImplementation(() =>
            stream([], new Error("offline")),
        );
        const run2 = exhausted.runner.watch({
            sessionId: "s1",
            treeMessages: [u1],
            activeMessageId: "u1",
        });
        expect(exhausted.runner.isWatching("s1")).toBe(true);
        await vi.advanceTimersByTimeAsync(500 + 1000 + 1500);
        await run2;
        expect(exhausted.getSlice().items.at(-1)).toMatchObject({
            status: "error",
            error: "network error",
        });

        const aborted = makeHarness();
        aborted.watchSession.mockImplementation(
            (_id, _afterSeq, signal: AbortSignal) => ({
                async *[Symbol.asyncIterator]() {
                    const wait = Promise.withResolvers<never>();
                    signal.addEventListener("abort", () => {
                        wait.reject(
                            new ConnectError("canceled", Code.Canceled),
                        );
                    });
                    yield textEvent(1n);
                    await wait.promise;
                },
            }),
        );
        const run3 = aborted.runner.watch({
            sessionId: "s1",
            treeMessages: [u1],
            activeMessageId: "u1",
        });
        await Promise.resolve();
        await aborted.runner.abort();
        await run3;
        expect(aborted.abortSession).toHaveBeenCalledWith("s1");
        expect(aborted.getSlice().items.at(-1)?.status).toBe("aborted");

        const canceled = makeHarness();
        canceled.watchSession
            .mockReturnValueOnce(stream([textEvent(1n)], new Error("drop")))
            .mockImplementationOnce(() => {
                canceled.runner.cancel();
                return stream([
                    textEvent(2n, "ignored"),
                    {
                        event: create(SessionEventSchema, {
                            seq: 3n,
                            kind: {
                                case: "stepStarted",
                                value: { messageId: "a2", parentId: "u1" },
                            },
                        }),
                    },
                ]);
            });
        const run4 = canceled.runner.watch({
            sessionId: "s1",
            treeMessages: [u1],
            activeMessageId: "u1",
        });
        await vi.advanceTimersByTimeAsync(500);
        await run4;
        expect(canceled.runner.isWatching("s1")).toBe(false);
    });
});
