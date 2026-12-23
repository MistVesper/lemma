import { afterEach, describe, expect, it, vi } from "vitest";

import type { Failure } from "@/gen/wire/Failure";
import type { Message } from "@/gen/wire/Message";
import type { MessageRole } from "@/gen/wire/MessageRole";
import type { SessionEvent } from "@/gen/wire/SessionEvent";
import type { SessionEventKind } from "@/gen/wire/SessionEventKind";
import type { SessionFrame } from "@/gen/wire/SessionFrame";
import type { TurnOutcome } from "@/gen/wire/TurnOutcome";
import { RpcError } from "@/rpc/errors";
import { wireEvent, wireFrame, wireMessage } from "@/testing/wire";

import { createActiveTurnRunner } from "./active-turn";
import type { ActiveTurnPorts, WatchPatch } from "./active-turn";
import type { ClientMessage } from "./client-message";
import { selectConversation } from "./conversation";
import type { LiveState } from "./live-state";
import { messageText } from "./message-text";
import type { RewindState } from "./session-rewind";
import type { TurnTarget } from "./turn-target";

const TARGET: TurnTarget = {
    providerId: "p1",
    model: "m1",
    webSearchMode: "tool",
    params: { case: "explicit", value: {} },
};

async function* frames(
    items: SessionFrame[],
    failure?: Error,
): AsyncGenerator<SessionFrame> {
    await Promise.resolve();
    yield* items;
    if (failure !== undefined) {
        throw failure;
    }
}

const batch = (
    events: SessionEvent[],
    extra: Partial<Pick<SessionFrame, "epoch" | "reset" | "lastOutcome">> = {},
): SessionFrame => wireFrame(events, extra);

const event = (seq: number, kind: SessionEventKind): SessionEvent =>
    wireEvent(seq, kind);

const turnStarted = (seq: number, messageId: string, parentId?: string) =>
    event(seq, {
        case: "turnStarted",
        value: {
            messageId,
            content: "hello",
            providerId: "p1",
            model: "m1",
            ...(parentId === undefined ? {} : { parentId }),
        },
    });

const stepStarted = (seq: number, messageId: string, parentId: string) =>
    event(seq, {
        case: "stepStarted",
        value: { messageId, parentId, providerId: "p1", model: "m1" },
    });

const textDelta = (seq: number, content = "hi") =>
    event(seq, { case: "textDelta", value: { blockIndex: 0, content } });

const settledEvent = (seq: number, message: Message) =>
    event(seq, { case: "messageSettled", value: message });

const ended = (seq: number, kind: "turnDone" | "turnAborted") =>
    event(seq, { case: kind });

const settled = (
    id: string,
    role: MessageRole,
    text: string,
    parentId?: string,
): Message =>
    wireMessage({
        id,
        role,
        status: "done",
        blocks: [{ case: "text", value: text }],
        ...(parentId === undefined ? {} : { parentId }),
    });

const u1 = settled("u1", "user", "q");

const quotaExhausted: Failure = {
    reason: "quota_exhausted",
    detail: "upstream 429: quota",
};

const rateLimited: Failure = {
    reason: "rate_limited",
    detail: "upstream 429: rate",
};

function makeHarness() {
    let slice: {
        messages: readonly ClientMessage[];
        leafId: string | undefined;
        live: LiveState | null;
        rewind: RewindState | null;
    } = { messages: [], leafId: undefined, live: null, rewind: null };
    const patches: WatchPatch[] = [];
    const reconnectingHistory: boolean[] = [];
    const sendInput = vi.fn<ActiveTurnPorts["sendInput"]>(() =>
        Promise.resolve({ messageId: "u1", disposition: "started" }),
    );
    const watchSession = vi.fn<ActiveTurnPorts["watchSession"]>();
    const abortSession = vi.fn<ActiveTurnPorts["abortSession"]>(() =>
        Promise.resolve({}),
    );
    const reloadSnapshot = vi.fn<ActiveTurnPorts["reloadSnapshot"]>(() =>
        Promise.resolve(null),
    );
    const runner = createActiveTurnRunner({
        patchStore: (patch) => {
            patches.push(patch);
            slice = { ...slice, ...patch };
            const reconnecting = slice.live?.reconnecting ?? false;
            if (reconnectingHistory.at(-1) !== reconnecting) {
                reconnectingHistory.push(reconnecting);
            }
        },
        sendInput,
        watchSession,
        abortSession,
        reloadSnapshot,
    });

    return {
        runner,
        getSlice: () => slice,
        turns: () => selectConversation(slice).settledTurns,
        patches,
        reconnectingHistory,
        sendInput,
        watchSession,
        abortSession,
        reloadSnapshot,
    };
}

const sendInput = (
    messages: readonly Message[],
    parentId: string | undefined,
    content: string,
    onRollback = vi.fn<() => void>(),
) => ({
    sessionId: "s1",
    messages,
    previousLeafId: parentId,
    previousRewind: null,
    targetParentId: parentId,
    branch: { case: "activeLeaf" as const },
    target: TARGET,
    content,
    onRollback,
});

const watchU1 = { sessionId: "s1", messages: [u1], leafId: "u1" };

const replyText = (reply: ClientMessage | undefined) =>
    reply === undefined ? undefined : messageText(reply);

/** The final reply after a watch whose only frame carries `lastOutcome`. */
const replyAfterOutcome = async (lastOutcome: TurnOutcome) => {
    const h = makeHarness();
    h.watchSession.mockReturnValueOnce(frames([batch([], { lastOutcome })]));
    await h.runner.watch(watchU1);
    return h.turns()[0]?.finalReply;
};

/**
 * The `abort()` call of a watch whose stream ended before `abortSession`
 * answered through `settle`.
 */
const abortAfterStreamEnd = async (
    settle: (gate: PromiseWithResolvers<object>) => void,
): Promise<void> => {
    const h = makeHarness();
    const streamFinish = Promise.withResolvers<undefined>();
    const abortGate = Promise.withResolvers<object>();
    h.abortSession.mockReturnValueOnce(abortGate.promise);
    h.watchSession.mockReturnValueOnce({
        async *[Symbol.asyncIterator]() {
            yield batch([textDelta(1)]);
            await streamFinish.promise;
            yield batch([ended(2, "turnDone")]);
        },
    });
    const runWatch = h.runner.watch(watchU1);
    await Promise.resolve();
    const abortCall = h.runner.abort();
    streamFinish.resolve(undefined);
    await runWatch;
    settle(abortGate);
    return abortCall;
};

afterEach(() => {
    vi.useRealTimers();
});

describe("createActiveTurnRunner", () => {
    it("sends a turn, resumes a dropped stream from (afterSeq, epoch), and keeps earlier turns", async () => {
        vi.useFakeTimers();
        const u0 = settled("u0", "user", "prior");
        const earlier = selectConversation({
            messages: [u0],
            leafId: "u0",
            live: null,
        }).settledTurns[0];
        const h = makeHarness();
        h.watchSession
            .mockReturnValueOnce(
                frames(
                    [
                        batch([], { epoch: 7 }),
                        batch(
                            [
                                turnStarted(1, "u1", "u0"),
                                stepStarted(2, "a1", "u1"),
                                textDelta(3, "a"),
                            ],
                            { epoch: 7 },
                        ),
                        batch([textDelta(4, "b")], { epoch: 7 }),
                    ],
                    new Error("dropped"),
                ),
            )
            .mockReturnValueOnce(
                frames([
                    batch(
                        [
                            textDelta(5, "c"),
                            settledEvent(
                                6,
                                settled("a1", "assistant", "abc", "u1"),
                            ),
                            ended(7, "turnDone"),
                        ],
                        { epoch: 7 },
                    ),
                ]),
            );

        const running = h.runner.send(sendInput([u0], "u0", "hello"));
        expect(h.getSlice().live?.unsettled.map((m) => m.parentId)).toEqual([
            "u0",
        ]);
        await vi.advanceTimersByTimeAsync(500);
        await running;

        expect(h.sendInput).toHaveBeenCalledWith(
            expect.objectContaining({
                sessionId: "s1",
                content: "hello",
                delivery: "start",
            }),
            expect.any(AbortSignal),
        );
        expect(
            h.watchSession.mock.calls.map((call) => call.slice(1, 3)),
        ).toEqual([
            [0, 0],
            [4, 7],
        ]);
        expect(h.reconnectingHistory).toEqual([false, true, false]);
        expect(h.reloadSnapshot).not.toHaveBeenCalled();
        expect(h.turns()[0]).toBe(earlier);
        expect(h.turns().map((turn) => turn.id)).toEqual(["u0", "u1"]);
        expect(replyText(h.turns()[1]?.finalReply)).toBe("abc");
        expect(h.getSlice().live).toBeNull();
    });

    it("reloads and watches the run again after a reset frame, and ends on the outcome a frame carried", async () => {
        const activeReset = makeHarness();
        activeReset.reloadSnapshot.mockResolvedValueOnce({
            messages: [u1],
            leafId: "u1",
            activeMessageId: "u1",
        });
        activeReset.watchSession
            .mockReturnValueOnce(frames([batch([], { epoch: 2, reset: true })]))
            .mockReturnValueOnce(
                frames([
                    batch([
                        stepStarted(1, "a1", "u1"),
                        textDelta(2, "resumed"),
                    ]),
                    batch([], { lastOutcome: { case: "done" } }),
                ]),
            );
        await activeReset.runner.watch(watchU1);
        expect(activeReset.reloadSnapshot).toHaveBeenCalledOnce();
        expect(
            activeReset.watchSession.mock.calls.map((call) => call.slice(1, 3)),
        ).toEqual([
            [0, 0],
            [0, 0],
        ]);
        const resumed = activeReset.turns()[0]?.finalReply;
        expect(resumed?.status).toBe("done");
        expect(replyText(resumed)).toBe("resumed");

        const settledReset = makeHarness();
        const fromDb = settled("a1", "assistant", "from db", "u1");
        settledReset.reloadSnapshot.mockResolvedValueOnce({
            messages: [u1, fromDb],
            leafId: "a1",
        });
        settledReset.watchSession.mockReturnValueOnce(
            frames([batch([], { epoch: 3, reset: true })]),
        );
        await settledReset.runner.watch(watchU1);
        expect(settledReset.watchSession).toHaveBeenCalledOnce();
        expect(settledReset.turns()[0]?.finalReply).toBe(fromDb);

        const [failed, aborted] = await Promise.all([
            replyAfterOutcome({ case: "error", value: quotaExhausted }),
            replyAfterOutcome({ case: "aborted" }),
        ]);
        expect(failed).toMatchObject({ id: "u1:outcome", status: "error" });
        expect(failed?.failure).toBe(quotaExhausted);
        expect(aborted).toMatchObject({ id: "u1:outcome", status: "aborted" });
        expect(aborted?.failure).toBeUndefined();
    });

    it("watches again after an empty stream while the session still runs a turn, and retries a failed reload like a dropped stream", async () => {
        vi.useFakeTimers();
        const running = makeHarness();
        running.reloadSnapshot.mockResolvedValueOnce({
            messages: [u1],
            leafId: "u1",
            activeMessageId: "u1",
        });
        running.watchSession
            .mockReturnValueOnce(frames([]))
            .mockReturnValueOnce(
                frames([
                    batch(
                        [
                            stepStarted(1, "a1", "u1"),
                            textDelta(2, "still running"),
                        ],
                        { epoch: 4 },
                    ),
                    batch([ended(3, "turnDone")]),
                ]),
            );

        const runningWatch = running.runner.watch(watchU1);
        await vi.advanceTimersByTimeAsync(500);
        await runningWatch;

        expect(
            running.watchSession.mock.calls.map((call) => call.slice(1, 3)),
        ).toEqual([
            [0, 0],
            [0, 0],
        ]);
        expect(running.reconnectingHistory).toEqual([false, true, false]);
        const reply = running.turns()[0]?.finalReply;
        expect(reply?.status).toBe("done");
        expect(replyText(reply)).toBe("still running");

        const gone = makeHarness();
        gone.watchSession.mockReturnValueOnce(frames([]));
        const goneWatch = gone.runner.watch(watchU1);
        await vi.advanceTimersByTimeAsync(500);
        await goneWatch;
        expect(gone.reloadSnapshot).toHaveBeenCalledOnce();
        expect(gone.watchSession).toHaveBeenCalledOnce();
        expect(gone.getSlice()).toMatchObject({ messages: [u1], live: null });

        const reloadFailed = makeHarness();
        reloadFailed.reloadSnapshot
            .mockRejectedValueOnce(new Error("snap failed"))
            .mockResolvedValueOnce({ messages: [u1], leafId: "u1" });
        reloadFailed.watchSession.mockImplementation(() => frames([]));

        const watching = reloadFailed.runner.watch(watchU1);
        await vi.advanceTimersByTimeAsync(500 + 1000);
        await watching;

        expect(reloadFailed.reloadSnapshot).toHaveBeenCalledTimes(2);
        expect(reloadFailed.reconnectingHistory).toEqual([false, true, false]);
        expect(reloadFailed.getSlice().live).toBeNull();
        expect(reloadFailed.turns().map((turn) => turn.id)).toEqual(["u1"]);
    });

    it("settles a reply left streaming when its stream ends without an outcome", async () => {
        const silentEnd = makeHarness();
        silentEnd.watchSession.mockReturnValueOnce(
            frames([
                batch([
                    turnStarted(1, "u1"),
                    stepStarted(2, "a1", "u1"),
                    textDelta(3, "partial"),
                ]),
            ]),
        );

        await silentEnd.runner.watch({
            sessionId: "s1",
            messages: [],
            leafId: undefined,
        });

        expect(silentEnd.reloadSnapshot).not.toHaveBeenCalled();
        const reply = silentEnd.turns()[0]?.finalReply;
        expect(reply?.status).toBe("done");
        expect(replyText(reply)).toBe("partial");
    });

    it("rolls back on sendInput failure, propagates abortSession errors, and cancels backoff timers immediately", async () => {
        vi.useFakeTimers();

        const sendFailed = makeHarness();
        const onRollback = vi.fn<() => void>();
        const before = [u1];
        sendFailed.sendInput.mockRejectedValueOnce(new Error("busy"));
        await expect(
            sendFailed.runner.send(sendInput(before, "u1", "hi", onRollback)),
        ).rejects.toThrow("busy");
        expect(sendFailed.watchSession).not.toHaveBeenCalled();
        expect(onRollback).toHaveBeenCalledOnce();
        expect(sendFailed.getSlice()).toMatchObject({
            messages: before,
            leafId: "u1",
            live: null,
            rewind: null,
        });

        const sendAborted = makeHarness();
        sendAborted.abortSession.mockRejectedValueOnce(new Error("no active"));
        sendAborted.sendInput.mockImplementation((_req, signal) => {
            const wait = Promise.withResolvers<never>();
            signal.addEventListener("abort", () => {
                wait.reject(new DOMException("canceled", "AbortError"));
            });
            return wait.promise;
        });
        const abortEarly = sendInput([], undefined, "abort early");
        const pendingSend = sendAborted.runner.send(abortEarly);
        await expect(sendAborted.runner.abort()).rejects.toThrow("no active");
        await pendingSend;
        expect(sendAborted.turns().at(-1)?.finalReply?.status).toBe("aborted");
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
                        wait.reject(new DOMException("canceled", "AbortError"));
                    });
                    yield batch([stepStarted(1, "a1", "u1"), textDelta(2)]);
                    await wait.promise;
                },
            }),
        );
        abortFailed.abortSession
            .mockRejectedValueOnce(new Error("rpc down"))
            .mockResolvedValueOnce({});
        const runAbort = abortFailed.runner.watch(watchU1);
        await Promise.resolve();
        await expect(abortFailed.runner.abort()).rejects.toThrow("rpc down");
        expect(abortFailed.runner.isWatching("s1")).toBe(true);
        await abortFailed.runner.abort();
        await runAbort;
        expect(abortFailed.turns().at(-1)?.finalReply).toMatchObject({
            id: "a1",
            status: "aborted",
        });

        const persistent = makeHarness();
        persistent.watchSession.mockImplementation(() =>
            frames([], new Error("offline")),
        );
        const runPersistent = persistent.runner.watch(watchU1);
        await vi.advanceTimersByTimeAsync(500 + 1000 + 2000 + 4000);
        expect(persistent.watchSession).toHaveBeenCalledTimes(5);
        expect(persistent.reconnectingHistory.at(-1)).toBe(true);
        await persistent.runner.abort();
        await runPersistent;
        expect(persistent.watchSession).toHaveBeenCalledTimes(5);
        expect(persistent.turns().at(-1)?.finalReply).toMatchObject({
            id: "u1:outcome",
            status: "aborted",
        });

        const canceledBackoff = makeHarness();
        canceledBackoff.watchSession.mockImplementation(() =>
            frames([batch([textDelta(1)])], new Error("drop")),
        );
        const runCanceled = canceledBackoff.runner.watch(watchU1);
        await Promise.resolve();
        await Promise.resolve();
        canceledBackoff.runner.cancel();
        await runCanceled;
        expect(canceledBackoff.watchSession).toHaveBeenCalledOnce();

        const midBackoffCancel = makeHarness();
        midBackoffCancel.watchSession.mockImplementation(() =>
            frames([batch([textDelta(1)])], new Error("drop")),
        );
        const runMidCancel = midBackoffCancel.runner.watch(watchU1);
        await vi.advanceTimersByTimeAsync(100);
        midBackoffCancel.runner.cancel();
        await runMidCancel;
        expect(midBackoffCancel.watchSession).toHaveBeenCalledOnce();

        const midBackoff = makeHarness();
        midBackoff.watchSession.mockImplementation(() =>
            frames([batch([textDelta(1)])], new Error("drop")),
        );
        const runMidBackoff = midBackoff.runner.watch(watchU1);
        await vi.advanceTimersByTimeAsync(100);
        expect(midBackoff.reconnectingHistory.at(-1)).toBe(true);
        await midBackoff.runner.abort();
        await runMidBackoff;
        expect(midBackoff.reconnectingHistory.at(-1)).toBe(false);
    });

    it("follows queued turns of one run, ends each on its outcome, and ignores stale aborts", async () => {
        const multi = makeHarness();
        const a1 = settled("a1", "assistant", "first reply", "u1");
        multi.watchSession.mockReturnValueOnce(
            frames([
                batch([
                    turnStarted(1, "u1"),
                    stepStarted(2, "a1", "u1"),
                    textDelta(3, "first reply"),
                    event(4, {
                        case: "queueUpdated",
                        value: [
                            {
                                messageId: "u2",
                                delivery: "followUp",
                                content: "next q",
                                providerId: "p1",
                                model: "m1",
                            },
                        ],
                    }),
                    settledEvent(5, a1),
                    ended(6, "turnDone"),
                    turnStarted(7, "u2", "a1"),
                    event(8, { case: "turnError", value: rateLimited }),
                ]),
            ]),
        );
        await multi.runner.send(sendInput([], undefined, "q1"));
        expect(multi.patches.some((p) => p.live?.queued.length === 1)).toBe(
            true,
        );
        expect(multi.turns().map((turn) => turn.id)).toEqual(["u1", "u2"]);
        expect(multi.turns()[0]?.finalReply).toBe(a1);
        expect(multi.turns()[1]?.finalReply).toMatchObject({
            id: "u2:outcome",
            status: "error",
        });
        expect(multi.turns()[1]?.finalReply?.failure).toBe(rateLimited);

        const abortedEvt = makeHarness();
        abortedEvt.watchSession.mockReturnValueOnce(
            frames([batch([ended(1, "turnAborted")])]),
        );
        await abortedEvt.runner.watch(watchU1);
        expect(abortedEvt.turns()[0]?.finalReply?.status).toBe("aborted");

        await expect(
            abortAfterStreamEnd((gate) => {
                gate.reject(new Error("late abort failure"));
            }),
        ).resolves.toBeUndefined();
        await expect(
            abortAfterStreamEnd((gate) => {
                gate.resolve({});
            }),
        ).resolves.toBeUndefined();

        const staleSendFail = makeHarness();
        const staleSendGate = Promise.withResolvers<never>();
        const staleRollback = vi.fn<() => void>();
        staleSendFail.sendInput.mockReturnValueOnce(staleSendGate.promise);
        const pendingStaleSend = staleSendFail.runner.send(
            sendInput([u1], "u1", "replaced", staleRollback),
        );
        staleSendFail.watchSession.mockReturnValueOnce(
            frames([batch([ended(1, "turnDone")])]),
        );
        const replacement = staleSendFail.runner.watch({
            ...watchU1,
            sessionId: "s2",
        });
        staleSendGate.reject(new Error("replaced failure"));
        await expect(pendingStaleSend).rejects.toThrow("replaced failure");
        await replacement;
        expect(staleRollback).not.toHaveBeenCalled();
    });

    it("ends the turn with the engine's failure when it refuses the watch", async () => {
        const refused = makeHarness();
        const sessionGone: Failure = {
            reason: "session_not_found",
            detail: "session not found",
        };
        refused.watchSession.mockImplementation(() => ({
            [Symbol.asyncIterator]: () => ({
                next: () => Promise.reject(new RpcError(sessionGone)),
            }),
        }));

        await refused.runner.watch(watchU1);

        expect(refused.watchSession).toHaveBeenCalledOnce();
        expect(refused.getSlice().live).toBeNull();
        expect(refused.turns().at(-1)?.finalReply).toMatchObject({
            id: "u1:outcome",
            status: "error",
        });
        expect(refused.turns().at(-1)?.finalReply?.failure).toBe(sessionGone);
    });
});
