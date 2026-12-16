import { create } from "@bufbuild/protobuf";
import { Code, ConnectError } from "@connectrpc/connect";
import { afterEach, describe, expect, it, vi } from "vitest";

import {
    InputDelivery,
    InputDisposition,
    RequestParamsSchema,
    SessionEventSchema,
    TurnOutcomeSchema,
    WatchSessionResponseSchema,
    WebSearchMode,
} from "@/gen/lemma/v1/agent_pb";
import type {
    SessionEvent,
    WatchSessionResponse,
} from "@/gen/lemma/v1/agent_pb";

import { EMPTY_SESSION_SLICE, groupTurns } from "./active-path";
import type { TurnStoreSlice } from "./active-path";
import { createActiveTurnRunner } from "./active-turn";
import type { ParsedMessageSnapshot, RewindState } from "./session-rewind";
import type { TurnTarget } from "./turn-target";
import type { UiMessage } from "./ui-message";

const TARGET: TurnTarget = {
    providerId: "p1",
    model: "m1",
    webSearchMode: WebSearchMode.TOOL,
    params: create(RequestParamsSchema),
};

async function* frames(
    items: WatchSessionResponse[],
    failure?: Error,
): AsyncGenerator<WatchSessionResponse> {
    await Promise.resolve();
    yield* items;
    if (failure !== undefined) {
        throw failure;
    }
}

const batch = (
    events: SessionEvent[],
    extra: Partial<
        Pick<WatchSessionResponse, "epoch" | "reset" | "lastOutcome">
    > = {},
): WatchSessionResponse =>
    create(WatchSessionResponseSchema, { events, ...extra });

const turnStartedEvent = (seq: bigint, messageId: string) =>
    create(SessionEventSchema, {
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
    });

const textEvent = (seq: bigint, content = "hi") =>
    create(SessionEventSchema, {
        seq,
        kind: {
            case: "blockDelta",
            value: {
                blockIndex: 0,
                part: { case: "text", value: { content } },
            },
        },
    });

function makeHarness() {
    let slice: TurnStoreSlice & { rewind: RewindState | null } = {
        ...EMPTY_SESSION_SLICE,
    };
    const reconnectingHistory: boolean[] = [];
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
    const reloadSnapshot = vi.fn<
        Parameters<typeof createActiveTurnRunner>[0]["reloadSnapshot"]
    >(() => Promise.resolve<ParsedMessageSnapshot | null>(null));
    const runner = createActiveTurnRunner({
        patchStore: (patch) => {
            if (patch.reconnecting !== undefined) {
                reconnectingHistory.push(patch.reconnecting);
            }
            slice = { ...slice, ...patch };
        },
        sendInput,
        watchSession,
        abortSession,
        reloadSnapshot,
        failedText: () => "network error",
    });

    return {
        runner,
        getSlice: () => slice,
        reconnectingHistory,
        sendInput,
        watchSession,
        abortSession,
        reloadSnapshot,
    };
}

afterEach(() => {
    vi.useRealTimers();
});

describe("createActiveTurnRunner", () => {
    it("watches batched streams with (afterSeq, epoch), preserves settledTurns references across deltas, and settles outcomes", async () => {
        vi.useFakeTimers();
        const priorUser: UiMessage = {
            id: "u0",
            role: "user",
            blocks: [{ kind: "text", text: "prior" }],
            content: "prior",
            thinking: "",
            status: "done",
            providerId: "",
            model: "",
            toolCalls: [],
        };
        const priorTurns = groupTurns([priorUser]);
        const priorTurnRef = priorTurns[0];

        const h = makeHarness();
        h.watchSession
            .mockReturnValueOnce(
                frames(
                    [
                        batch([], { epoch: 7n }),
                        batch(
                            [turnStartedEvent(1n, "u1"), textEvent(2n, "a")],
                            { epoch: 7n },
                        ),
                        batch([textEvent(3n, "b")], { epoch: 7n }),
                    ],
                    new Error("dropped"),
                ),
            )
            .mockReturnValueOnce(
                frames([
                    batch(
                        [
                            textEvent(4n, "c"),
                            create(SessionEventSchema, {
                                seq: 5n,
                                kind: { case: "turnDone", value: {} },
                            }),
                        ],
                        { epoch: 7n },
                    ),
                ]),
            );

        const running = h.runner.send({
            sessionId: "s1",
            treeMessages: [priorUser],
            baseSettledTurns: priorTurns,
            previousSettledTurns: priorTurns,
            previousLeafId: "u0",
            previousRewind: null,
            targetParentId: "u0",
            branch: undefined,
            target: TARGET,
            content: "hello",
        });

        await vi.advanceTimersByTimeAsync(500);
        await running;

        expect(h.watchSession).toHaveBeenNthCalledWith(
            1,
            "s1",
            0n,
            0n,
            expect.any(AbortSignal),
        );
        expect(h.watchSession).toHaveBeenNthCalledWith(
            2,
            "s1",
            3n,
            7n,
            expect.any(AbortSignal),
        );
        expect(h.reconnectingHistory).toEqual([false, true, false, false]);
        expect(h.reloadSnapshot).not.toHaveBeenCalled();
        expect(h.getSlice().settledTurns[0]).toBe(priorTurnRef);
        expect(h.getSlice().settledTurns[1]?.finalReply?.content).toBe("abc");
        expect(h.getSlice().liveTurn).toBeNull();
    });

    it("handles reset frames (both active and completed) and lastOutcome fallback without terminal events", async () => {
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

        const activeReset = makeHarness();
        activeReset.reloadSnapshot.mockResolvedValueOnce({
            treeMessages: [u1],
            leafId: "u1",
            settledTurns: [],
            activeMessageId: "u1",
        });
        activeReset.watchSession.mockReturnValueOnce(
            frames([
                batch([], { epoch: 2n, reset: true }),
                batch([textEvent(10n, "resumed")]),
                batch([], {
                    lastOutcome: create(TurnOutcomeSchema, {
                        kind: { case: "done", value: {} },
                    }),
                }),
            ]),
        );
        await activeReset.runner.watch({
            sessionId: "s1",
            treeMessages: [u1],
            activeMessageId: "u1",
        });
        expect(activeReset.reloadSnapshot).toHaveBeenCalledOnce();
        expect(
            activeReset.getSlice().settledTurns[0]?.finalReply,
        ).toMatchObject({ content: "resumed", status: "done" });

        const settledReset = makeHarness();
        const doneReply: UiMessage = {
            id: "a1",
            parentId: "u1",
            role: "assistant",
            blocks: [{ kind: "text", text: "from db" }],
            content: "from db",
            thinking: "",
            status: "done",
            providerId: "p1",
            model: "m1",
            toolCalls: [],
        };
        settledReset.reloadSnapshot.mockResolvedValueOnce({
            treeMessages: [u1, doneReply],
            leafId: "a1",
            settledTurns: groupTurns([u1, doneReply]),
            activeMessageId: undefined,
        });
        settledReset.watchSession.mockReturnValueOnce(
            frames([batch([], { epoch: 3n, reset: true })]),
        );
        await settledReset.runner.watch({
            sessionId: "s1",
            treeMessages: [u1],
            activeMessageId: "u1",
        });
        expect(
            settledReset.getSlice().settledTurns[0]?.finalReply?.content,
        ).toBe("from db");

        const errOutcome = makeHarness();
        errOutcome.watchSession.mockReturnValueOnce(
            frames([
                batch([], {
                    lastOutcome: create(TurnOutcomeSchema, {
                        kind: {
                            case: "error",
                            value: { message: "quota exceeded" },
                        },
                    }),
                }),
            ]),
        );
        await errOutcome.runner.watch({
            sessionId: "s1",
            treeMessages: [u1],
            activeMessageId: "u1",
        });
        expect(errOutcome.getSlice().settledTurns[0]?.finalReply).toMatchObject(
            { status: "error", error: "quota exceeded" },
        );

        const abortOutcome = makeHarness();
        abortOutcome.watchSession.mockReturnValueOnce(
            frames([
                batch([], {
                    lastOutcome: create(TurnOutcomeSchema, {
                        kind: { case: "aborted", value: {} },
                    }),
                }),
            ]),
        );
        await abortOutcome.runner.watch({
            sessionId: "s1",
            treeMessages: [u1],
            activeMessageId: "u1",
        });
        expect(
            abortOutcome.getSlice().settledTurns[0]?.finalReply?.status,
        ).toBe("aborted");

        const emptyErrOutcome = makeHarness();
        emptyErrOutcome.watchSession.mockReturnValueOnce(
            frames([
                batch([textEvent(0n)], {
                    lastOutcome: create(TurnOutcomeSchema, {
                        kind: { case: "error", value: { message: "" } },
                    }),
                }),
            ]),
        );
        await emptyErrOutcome.runner.watch({
            sessionId: "s1",
            treeMessages: [u1],
            activeMessageId: "u1",
        });
        expect(
            emptyErrOutcome.getSlice().settledTurns[0]?.finalReply,
        ).toMatchObject({ status: "error", error: undefined });
    });

    it("watches again after an empty stream while the session still runs a turn, and retries a failed reload like a dropped stream", async () => {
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
        const running = makeHarness();
        running.reloadSnapshot.mockResolvedValueOnce({
            treeMessages: [u1],
            leafId: "u1",
            settledTurns: [],
            activeMessageId: "u1",
        });
        running.watchSession
            .mockReturnValueOnce(frames([]))
            .mockReturnValueOnce(
                frames([
                    batch([textEvent(1n, "still running")], { epoch: 4n }),
                    batch([
                        create(SessionEventSchema, {
                            seq: 2n,
                            kind: { case: "turnDone", value: {} },
                        }),
                    ]),
                ]),
            );

        await running.runner.watch({
            sessionId: "s1",
            treeMessages: [u1],
            activeMessageId: "u1",
        });

        expect(
            running.watchSession.mock.calls.map((c) => c.slice(1, 3)),
        ).toEqual([
            [0n, 0n],
            [0n, 0n],
        ]);
        expect(running.getSlice().settledTurns[0]?.finalReply).toMatchObject({
            content: "still running",
            status: "done",
        });

        vi.useFakeTimers();
        const reloadFailed = makeHarness();
        reloadFailed.reloadSnapshot
            .mockRejectedValueOnce(new Error("snap failed"))
            .mockResolvedValueOnce({
                treeMessages: [u1],
                leafId: "u1",
                settledTurns: groupTurns([u1]),
                activeMessageId: undefined,
            });
        reloadFailed.watchSession.mockImplementation(() => frames([]));

        const watching = reloadFailed.runner.watch({
            sessionId: "s1",
            treeMessages: [u1],
            activeMessageId: "u1",
        });
        await vi.advanceTimersByTimeAsync(500);
        await watching;

        expect(reloadFailed.reloadSnapshot).toHaveBeenCalledTimes(2);
        expect(reloadFailed.reconnectingHistory).toContain(true);
        expect(reloadFailed.getSlice()).toMatchObject({
            liveTurn: null,
            streaming: false,
            reconnecting: false,
        });
        expect(reloadFailed.getSlice().settledTurns.map((t) => t.id)).toEqual([
            "u1",
        ]);
    });

    it("settles a reply left streaming when its stream ends without an outcome", async () => {
        const silentEnd = makeHarness();
        silentEnd.watchSession.mockReturnValueOnce(
            frames([batch([textEvent(1n, "partial")])]),
        );

        await silentEnd.runner.watch({
            sessionId: "s1",
            treeMessages: [],
            activeMessageId: "u1",
        });

        expect(silentEnd.reloadSnapshot).not.toHaveBeenCalled();
        expect(silentEnd.getSlice().settledTurns[0]?.finalReply).toMatchObject({
            content: "partial",
            status: "done",
        });
    });

    it("rolls back on sendInput failure, propagates abortSession errors, and cancels backoff timers immediately", async () => {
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
        const baseTurns = groupTurns([u1]);

        const sendFailed = makeHarness();
        const onRollback = vi.fn<() => void>();
        sendFailed.sendInput.mockRejectedValueOnce(new Error("busy"));
        await expect(
            sendFailed.runner.send({
                sessionId: "s1",
                treeMessages: [u1],
                baseSettledTurns: [],
                previousSettledTurns: baseTurns,
                previousLeafId: "u1",
                previousRewind: null,
                targetParentId: "u1",
                branch: undefined,
                target: TARGET,
                content: "hi",
                onRollback,
            }),
        ).rejects.toThrow("busy");
        expect(sendFailed.watchSession).not.toHaveBeenCalled();
        expect(onRollback).toHaveBeenCalledOnce();
        expect(sendFailed.getSlice().settledTurns).toBe(baseTurns);
        expect(sendFailed.getSlice().liveTurn).toBeNull();
        expect(sendFailed.getSlice().streaming).toBe(false);

        const sendAborted = makeHarness();
        sendAborted.abortSession.mockRejectedValueOnce(new Error("no active"));
        sendAborted.sendInput.mockImplementation((_req, signal) => {
            const wait = Promise.withResolvers<never>();
            signal.addEventListener("abort", () => {
                wait.reject(new ConnectError("canceled", Code.Canceled));
            });
            return wait.promise;
        });
        const abortEarly = {
            sessionId: "s1",
            treeMessages: [],
            baseSettledTurns: [],
            previousSettledTurns: [],
            previousLeafId: undefined,
            previousRewind: null,
            targetParentId: undefined,
            branch: undefined,
            target: TARGET,
            content: "abort early",
        };
        const pendingSend = sendAborted.runner.send(abortEarly);
        await expect(sendAborted.runner.abort()).rejects.toThrow("no active");
        await pendingSend;
        expect(
            sendAborted.getSlice().settledTurns.at(-1)?.finalReply?.status,
        ).toBe("aborted");
        const resent = sendAborted.runner.send(abortEarly);
        await sendAborted.runner.abort();
        await resent;
        expect(sendAborted.abortSession).toHaveBeenCalledTimes(2);

        const abortFailed = makeHarness();
        abortFailed.watchSession.mockImplementation(
            (_id, _afterSeq, _epoch, signal: AbortSignal) => ({
                async *[Symbol.asyncIterator]() {
                    const wait = Promise.withResolvers<never>();
                    signal.addEventListener("abort", () => {
                        wait.reject(
                            new ConnectError("canceled", Code.Canceled),
                        );
                    });
                    yield batch([textEvent(1n)]);
                    await wait.promise;
                },
            }),
        );
        abortFailed.abortSession
            .mockRejectedValueOnce(new Error("rpc down"))
            .mockResolvedValueOnce({});
        const runAbort = abortFailed.runner.watch({
            sessionId: "s1",
            treeMessages: [u1],
            activeMessageId: "u1",
        });
        await Promise.resolve();
        await expect(abortFailed.runner.abort()).rejects.toThrow("rpc down");
        expect(abortFailed.runner.isWatching("s1")).toBe(true);
        await abortFailed.runner.abort();
        await runAbort;
        expect(
            abortFailed.getSlice().settledTurns.at(-1)?.finalReply?.status,
        ).toBe("aborted");

        const exhausted = makeHarness();
        exhausted.watchSession.mockImplementation(() =>
            frames([], new Error("offline")),
        );
        const runExhausted = exhausted.runner.watch({
            sessionId: "s1",
            treeMessages: [u1],
            activeMessageId: "u1",
        });
        await vi.advanceTimersByTimeAsync(500 + 1000 + 1500);
        await runExhausted;
        expect(
            exhausted.getSlice().settledTurns.at(-1)?.finalReply,
        ).toMatchObject({ status: "error", error: "network error" });

        const canceledBackoff = makeHarness();
        canceledBackoff.watchSession.mockImplementation(() =>
            frames([batch([textEvent(1n)])], new Error("drop")),
        );
        const runCanceled = canceledBackoff.runner.watch({
            sessionId: "s1",
            treeMessages: [u1],
            activeMessageId: "u1",
        });
        await Promise.resolve();
        await Promise.resolve();
        canceledBackoff.runner.cancel();
        await runCanceled;
        expect(canceledBackoff.watchSession).toHaveBeenCalledOnce();

        const midBackoffCancel = makeHarness();
        midBackoffCancel.watchSession.mockImplementation(() =>
            frames([batch([textEvent(1n)])], new Error("drop")),
        );
        const runMidCancel = midBackoffCancel.runner.watch({
            sessionId: "s1",
            treeMessages: [u1],
            activeMessageId: "u1",
        });
        await vi.advanceTimersByTimeAsync(100);
        midBackoffCancel.runner.cancel();
        await runMidCancel;
        expect(midBackoffCancel.watchSession).toHaveBeenCalledOnce();

        const midBackoff = makeHarness();
        midBackoff.watchSession.mockImplementation(() =>
            frames([batch([textEvent(1n)])], new Error("drop")),
        );
        const runMidBackoff = midBackoff.runner.watch({
            sessionId: "s1",
            treeMessages: [u1],
            activeMessageId: "u1",
        });
        await vi.advanceTimersByTimeAsync(100);
        expect(midBackoff.reconnectingHistory.at(-1)).toBe(true);
        await midBackoff.runner.abort();
        await runMidBackoff;
        expect(midBackoff.reconnectingHistory.at(-1)).toBe(false);
    });

    it("handles queueUpdated, multi-turn promotion, turnError, turnAborted, and stale abort rejections", async () => {
        const u1: UiMessage = {
            id: "u1",
            role: "user",
            blocks: [{ kind: "text", text: "q1" }],
            content: "q1",
            thinking: "",
            status: "done",
            providerId: "",
            model: "",
            toolCalls: [],
        };

        const multi = makeHarness();
        multi.watchSession.mockReturnValueOnce(
            frames([
                batch([
                    turnStartedEvent(1n, "u1"),
                    textEvent(2n, "first reply"),
                    create(SessionEventSchema, {
                        seq: 3n,
                        kind: {
                            case: "queueUpdated",
                            value: {
                                items: [
                                    {
                                        messageId: "q-1",
                                        delivery: InputDelivery.FOLLOW_UP,
                                        content: "next q",
                                        providerId: "p1",
                                        model: "m1",
                                    },
                                ],
                            },
                        },
                    }),
                    turnStartedEvent(4n, "u2"),
                    create(SessionEventSchema, {
                        seq: 5n,
                        kind: {
                            case: "turnError",
                            value: { message: "rate limited" },
                        },
                    }),
                ]),
            ]),
        );
        await multi.runner.send({
            sessionId: "s1",
            treeMessages: [],
            baseSettledTurns: [],
            previousSettledTurns: [],
            previousLeafId: undefined,
            previousRewind: null,
            targetParentId: undefined,
            branch: undefined,
            target: TARGET,
            content: "q1",
        });
        expect(multi.getSlice().settledTurns.map((t) => t.id)).toEqual([
            "u1",
            "u2",
        ]);
        expect(multi.getSlice().settledTurns[1]?.finalReply).toMatchObject({
            status: "error",
            error: "rate limited",
        });

        const abortedEvt = makeHarness();
        abortedEvt.watchSession.mockReturnValueOnce(
            frames([
                batch([
                    create(SessionEventSchema, {
                        seq: 1n,
                        kind: { case: "turnAborted", value: {} },
                    }),
                ]),
            ]),
        );
        await abortedEvt.runner.watch({
            sessionId: "s1",
            treeMessages: [u1],
            activeMessageId: "u1",
        });
        expect(abortedEvt.getSlice().settledTurns[0]?.finalReply?.status).toBe(
            "aborted",
        );

        const staleAbort = makeHarness();
        const streamFinish = Promise.withResolvers<undefined>();
        const abortGate = Promise.withResolvers<never>();
        staleAbort.abortSession.mockReturnValueOnce(abortGate.promise);
        staleAbort.watchSession.mockReturnValueOnce({
            async *[Symbol.asyncIterator]() {
                yield batch([textEvent(1n)]);
                await streamFinish.promise;
                yield batch([
                    create(SessionEventSchema, {
                        seq: 2n,
                        kind: { case: "turnDone", value: {} },
                    }),
                ]);
            },
        });
        const runWatch = staleAbort.runner.watch({
            sessionId: "s1",
            treeMessages: [u1],
            activeMessageId: "u1",
        });
        await Promise.resolve();
        const abortCall = staleAbort.runner.abort();
        streamFinish.resolve(undefined);
        await runWatch;
        abortGate.reject(new Error("late abort failure"));
        await expect(abortCall).resolves.toBeUndefined();

        const staleAbortOk = makeHarness();
        const streamFinishOk = Promise.withResolvers<undefined>();
        const abortOkGate = Promise.withResolvers<object>();
        staleAbortOk.abortSession.mockReturnValueOnce(abortOkGate.promise);
        staleAbortOk.watchSession.mockReturnValueOnce({
            async *[Symbol.asyncIterator]() {
                yield batch([textEvent(1n)]);
                await streamFinishOk.promise;
                yield batch([
                    create(SessionEventSchema, {
                        seq: 2n,
                        kind: { case: "turnDone", value: {} },
                    }),
                ]);
            },
        });
        const runWatchOk = staleAbortOk.runner.watch({
            sessionId: "s1",
            treeMessages: [u1],
            activeMessageId: "u1",
        });
        await Promise.resolve();
        const abortOkCall = staleAbortOk.runner.abort();
        streamFinishOk.resolve(undefined);
        await runWatchOk;
        abortOkGate.resolve({});
        await expect(abortOkCall).resolves.toBeUndefined();

        const staleSendFail = makeHarness();
        const staleSendGate = Promise.withResolvers<never>();
        const staleRollback = vi.fn<() => void>();
        staleSendFail.sendInput.mockReturnValueOnce(staleSendGate.promise);
        const pendingStaleSend = staleSendFail.runner.send({
            sessionId: "s1",
            treeMessages: [u1],
            baseSettledTurns: [],
            previousSettledTurns: [],
            previousLeafId: "u1",
            previousRewind: null,
            targetParentId: "u1",
            branch: undefined,
            target: TARGET,
            content: "replaced",
            onRollback: staleRollback,
        });
        staleSendFail.watchSession.mockReturnValueOnce(
            frames([
                batch([
                    create(SessionEventSchema, {
                        seq: 1n,
                        kind: { case: "turnDone", value: {} },
                    }),
                ]),
            ]),
        );
        const replacement = staleSendFail.runner.watch({
            sessionId: "s2",
            treeMessages: [u1],
            activeMessageId: "u1",
        });
        staleSendGate.reject(new Error("replaced failure"));
        await expect(pendingStaleSend).rejects.toThrow("replaced failure");
        await replacement;
        expect(staleRollback).not.toHaveBeenCalled();
    });
});
