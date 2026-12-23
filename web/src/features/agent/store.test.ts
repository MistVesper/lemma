import { afterEach, beforeEach, describe, expect, it, vi } from "vitest";

import { stopSessionStatusWatch } from "@/features/session";
import type { InputDisposition } from "@/gen/wire/InputDisposition";
import type { ListMessagesReply } from "@/gen/wire/ListMessagesReply";
import type { Message } from "@/gen/wire/Message";
import type { Session } from "@/gen/wire/Session";
import type { SessionEventKind } from "@/gen/wire/SessionEventKind";
import type { SessionFrame } from "@/gen/wire/SessionFrame";
import { ENGINE_DISCONNECTED, RpcError } from "@/rpc/errors";
import { wireEvent, wireFrame, wireMessage, wireSession } from "@/testing/wire";

import { selectConversation } from "./conversation";
import type { ConversationTurn } from "./conversation";
import { openLive } from "./live-state";
import { messageText } from "./message-text";
import { forgetSession, useActiveSessionStore } from "./store";
import type { TurnTarget } from "./turn-target";

const target = (providerId: string, model: string): TurnTarget => ({
    providerId,
    model,
    webSearchMode: "tool",
    params: { case: "explicit", value: {} },
});

type Stream = AsyncIterable<SessionFrame>;

type MessageInit = Parameters<typeof wireMessage>[0];

const rpc = vi.hoisted(() => ({
    createSession: vi.fn<(req: object) => Promise<Session>>(),
    listMessages:
        vi.fn<(req: { sessionId: string }) => Promise<ListMessagesReply>>(),
    setSessionLeaf:
        vi.fn<
            (req: { sessionId: string; leafId?: string }) => Promise<unknown>
        >(),
    setMessageLabel:
        vi.fn<
            (req: {
                sessionId: string;
                messageId: string;
                label: string;
            }) => Promise<Message>
        >(),
    sendInput:
        vi.fn<
            (
                req: object,
                signal?: AbortSignal,
            ) => Promise<{ messageId: string; disposition: InputDisposition }>
        >(),
    watchSession:
        vi.fn<
            (
                req: { sessionId: string; afterSeq: number; epoch: number },
                signal: AbortSignal,
            ) => Stream
        >(),
    abortSession: vi.fn<(req: { sessionId: string }) => Promise<void>>(),
    getDraft: vi.fn<(req: { sessionId?: string }) => Promise<string>>(),
    setDraft:
        vi.fn<(req: { sessionId?: string; text: string }) => Promise<void>>(),
}));

vi.mock("@/rpc/clients", () => ({
    agentClient: {
        sendInput: rpc.sendInput,
        watchSession: rpc.watchSession,
        abortSession: rpc.abortSession,
    },
    sessionClient: {
        createSession: rpc.createSession,
        listMessages: rpc.listMessages,
        setSessionLeaf: rpc.setSessionLeaf,
        setMessageLabel: rpc.setMessageLabel,
        getDraft: rpc.getDraft,
        setDraft: rpc.setDraft,
    },
}));

const eventFrame = (seq: number, kind: SessionEventKind): SessionFrame =>
    wireFrame([wireEvent(seq, kind)]);

const turnStarted = (
    seq: number,
    messageId: string,
    parentId?: string,
    content = "hi",
) =>
    eventFrame(seq, {
        case: "turnStarted",
        value: {
            messageId,
            content,
            providerId: "p1",
            model: "m1",
            ...(parentId === undefined ? {} : { parentId }),
        },
    });
const stepStarted = (seq: number, messageId: string, parentId: string) =>
    eventFrame(seq, {
        case: "stepStarted",
        value: { messageId, parentId, providerId: "p1", model: "m1" },
    });
const text = (seq: number, content: string, blockIndex = 0) =>
    eventFrame(seq, { case: "textDelta", value: { blockIndex, content } });
const thinking = (seq: number, content: string, blockIndex = 0) =>
    eventFrame(seq, { case: "thinkingDelta", value: { blockIndex, content } });
const turnDone = (seq: number) => eventFrame(seq, { case: "turnDone" });

const textBlocks = (value: string) => [{ case: "text" as const, value }];

async function* stream(
    frames: SessionFrame[],
    failure?: Error,
): AsyncGenerator<SessionFrame> {
    await Promise.resolve();
    yield* frames;
    if (failure !== undefined) {
        throw failure;
    }
}

async function* untilAborted(
    frames: SessionFrame[],
    signal: AbortSignal,
): AsyncGenerator<SessionFrame> {
    yield* stream(frames);
    const aborted = Promise.withResolvers<never>();
    const reject = () => {
        aborted.reject(new DOMException("aborted", "AbortError"));
    };
    signal.addEventListener("abort", reject);
    if (signal.aborted) {
        reject();
    }
    await aborted.promise;
}

const treeResponse = (
    messages: MessageInit[],
    leafId?: string,
    activeMessageId?: string,
): ListMessagesReply => ({
    messages: messages.map((init) => wireMessage(init)),
    ...(leafId === undefined ? {} : { leafId }),
    ...(activeMessageId === undefined ? {} : { activeMessageId }),
});

const state = () => useActiveSessionStore.getState();
const conversation = () => selectConversation(state());
const replyText = (turn: ConversationTurn | null | undefined) =>
    turn?.finalReply === undefined ? undefined : messageText(turn.finalReply);

beforeEach(() => {
    stopSessionStatusWatch();
    useActiveSessionStore.getState().reset();
    vi.resetAllMocks();
    rpc.sendInput.mockResolvedValue({
        messageId: "user-msg",
        disposition: "started",
    });
    rpc.abortSession.mockResolvedValue();
    rpc.getDraft.mockResolvedValue("");
    rpc.setDraft.mockResolvedValue();
});

afterEach(() => {
    stopSessionStatusWatch();
    localStorage.clear();
    vi.useRealTimers();
});

describe("open", () => {
    it("loads full tree oldest first, hydrates tools and details, and derives settledTurns", async () => {
        rpc.listMessages.mockResolvedValue(
            treeResponse(
                [
                    {
                        id: "user-1",
                        role: "user",
                        blocks: textBlocks("read it"),
                    },
                    {
                        id: "assistant-1",
                        parentId: "user-1",
                        role: "assistant",
                        status: "done",
                        blocks: [
                            {
                                case: "toolCall",
                                value: {
                                    id: "call-1",
                                    name: "read_file",
                                    arguments: "{}",
                                },
                            },
                            {
                                case: "toolCall",
                                value: {
                                    id: "call-2",
                                    name: "bash",
                                    arguments: "{}",
                                },
                            },
                        ],
                    },
                    {
                        id: "tool-1",
                        parentId: "assistant-1",
                        role: "tool",
                        status: "done",
                        blocks: textBlocks("file contents"),
                        toolResult: {
                            toolCallId: "call-1",
                            toolName: "read_file",
                            isError: true,
                            details: '{"path":"a.txt"}',
                        },
                    },
                    {
                        id: "user-alt",
                        role: "user",
                        blocks: textBlocks("other root"),
                    },
                ],
                "tool-1",
            ),
        );

        await state().open("session-1");

        expect(state().loadState).toEqual({ status: "ready" });
        expect(state().messages).toHaveLength(4);
        expect(state().leafId).toBe("tool-1");
        expect(conversation().settledTurns).toHaveLength(1);
        expect(conversation().settledTurns[0]?.steps).toMatchObject([
            {
                id: "call-1",
                toolName: "read_file",
                isError: true,
                state: "done",
                detail: { kind: "output", text: "file contents" },
            },
            { id: "call-2", toolName: "bash", isError: false, state: "done" },
        ]);
    });

    it("guards A -> B -> A rapid switches via openGen and transitions loadState to error on failure", async () => {
        const firstA = Promise.withResolvers<ListMessagesReply>();
        const secondA = Promise.withResolvers<ListMessagesReply>();
        rpc.listMessages
            .mockReturnValueOnce(firstA.promise)
            .mockResolvedValueOnce(treeResponse([], ""))
            .mockReturnValueOnce(secondA.promise);

        const openingFirstA = state().open("session-1");
        await state().open("session-2");
        const openingSecondA = state().open("session-1");

        firstA.resolve(
            treeResponse(
                [{ id: "u-stale", role: "user", blocks: textBlocks("stale") }],
                "u-stale",
            ),
        );
        await openingFirstA;
        expect(state().loadState).toEqual({ status: "loading" });

        secondA.resolve(
            treeResponse(
                [{ id: "u-fresh", role: "user", blocks: textBlocks("fresh") }],
                "u-fresh",
            ),
        );
        await openingSecondA;
        expect(conversation().settledTurns.map((t) => t.id)).toEqual([
            "u-fresh",
        ]);

        const failure = new Error("db locked");
        rpc.listMessages.mockRejectedValueOnce(failure);
        await state().open("session-1");
        expect(state().loadState).toEqual({ status: "error", error: failure });

        const staleErr = Promise.withResolvers<ListMessagesReply>();
        rpc.listMessages
            .mockReturnValueOnce(staleErr.promise)
            .mockResolvedValueOnce(treeResponse([]));
        const failingOld = state().open("session-err");
        await state().open("session-ok");
        staleErr.reject(new Error("late failure"));
        await failingOld;
        expect(state().sessionId).toBe("session-ok");
        expect(state().loadState).toEqual({ status: "ready" });
    });

    it("automatically watches activeMessageId on open and avoids duplicate watchers", async () => {
        const ts = 1000;
        rpc.listMessages.mockResolvedValueOnce(
            treeResponse(
                [
                    {
                        id: "u0",
                        role: "user",
                        blocks: textBlocks("old"),
                        createdAt: ts,
                    },
                    {
                        id: "a0",
                        parentId: "u0",
                        role: "assistant",
                        blocks: textBlocks("ok"),
                    },
                    {
                        id: "u1",
                        parentId: "a0",
                        role: "user",
                        blocks: textBlocks("live q"),
                        createdAt: ts,
                    },
                ],
                "u1",
                "u1",
            ),
        );
        rpc.watchSession.mockImplementation((_req, signal) =>
            untilAborted(
                [
                    turnStarted(1, "u1", "a0", "live q"),
                    stepStarted(2, "a1", "u1"),
                    text(3, "partial done"),
                ],
                signal,
            ),
        );

        const opening = state().open("session-1");
        await vi.waitFor(() => {
            expect(state().live).not.toBeNull();
            expect(replyText(conversation().liveTurn)).toBe("partial done");
        });
        expect(conversation().settledTurns).toHaveLength(1);

        await state().open("session-1");
        expect(rpc.watchSession).toHaveBeenCalledTimes(1);

        await state().abort();
        await opening;
        expect(state().live).toBeNull();
        expect(conversation().liveTurn).toBeNull();
        expect(conversation().settledTurns).toHaveLength(2);
    });
});

describe("send, steer, followUp, and startNewSession", () => {
    beforeEach(async () => {
        rpc.listMessages.mockResolvedValue(treeResponse([]));
        await state().open("session-1");
    });

    it("streams ordered blocks with messageSettled without redundant listMessages reload", async () => {
        rpc.listMessages.mockClear();
        rpc.watchSession.mockReturnValue(
            stream([
                turnStarted(1, "user-msg", undefined, "what is in a?"),
                stepStarted(2, "assistant-1", "user-msg"),
                thinking(3, "let me look", 0),
                eventFrame(3, {
                    case: "messageSettled",
                    value: wireMessage({
                        id: "assistant-1",
                        parentId: "user-msg",
                        role: "assistant",
                        status: "done",
                        blocks: [
                            {
                                case: "thinking",
                                value: { thinking: "let me look" },
                            },
                            {
                                case: "toolCall",
                                value: {
                                    id: "call-1",
                                    name: "bash",
                                    arguments: '{"command":"cat a"}',
                                },
                            },
                        ],
                    }),
                }),
                eventFrame(4, {
                    case: "toolCallStarted",
                    value: {
                        blockIndex: 1,
                        callId: "call-1",
                        name: "bash",
                        arguments: '{"command":"cat a"}',
                    },
                }),
                eventFrame(5, {
                    case: "toolCallUpdated",
                    value: { callId: "call-1", outputDelta: "A" },
                }),
                eventFrame(6, {
                    case: "messageSettled",
                    value: wireMessage({
                        id: "tool-1",
                        parentId: "assistant-1",
                        role: "tool",
                        blocks: textBlocks("A"),
                        toolResult: {
                            toolCallId: "call-1",
                            toolName: "bash",
                            isError: false,
                            details: '{"exit_code":0,"stdout":"A"}',
                        },
                    }),
                }),
                stepStarted(7, "assistant-2", "tool-1"),
                text(8, "It says A.", 0),
                turnDone(9),
            ]),
        );

        await state().send(target("provider-1", "model-1"), "what is in a?");

        expect(rpc.sendInput.mock.lastCall?.[0]).toEqual({
            sessionId: "session-1",
            content: "what is in a?",
            ...target("provider-1", "model-1"),
            delivery: "start",
            branch: { case: "activeLeaf" },
        });
        expect(rpc.listMessages).not.toHaveBeenCalled();
        expect(state().leafId).toBe("assistant-2");
        expect(conversation().settledTurns).toHaveLength(1);
        expect(conversation().settledTurns[0]?.steps).toHaveLength(2);
        expect(replyText(conversation().settledTurns[0])).toBe("It says A.");
        expect(conversation().liveTurn).toBeNull();
        expect(state().live).toBeNull();
    });

    it("sends the branch of a root and of an explicit parent", async () => {
        rpc.sendInput
            .mockResolvedValueOnce({
                messageId: "u-root",
                disposition: "started",
            })
            .mockResolvedValueOnce({
                messageId: "u-branch",
                disposition: "started",
            });
        rpc.watchSession.mockReturnValue(
            stream([
                turnStarted(1, "u-root", ""),
                stepStarted(2, "a-1", "u-root"),
                text(3, "hi"),
                turnDone(4),
            ]),
        );

        await state().send(target("p1", "m1"), "new root", "");

        expect(rpc.sendInput.mock.lastCall?.[0]).toEqual({
            sessionId: "session-1",
            content: "new root",
            ...target("p1", "m1"),
            delivery: "start",
            branch: { case: "root" },
        });
        expect(conversation().settledTurns.map((t) => t.id)).toEqual([
            "u-root",
        ]);

        rpc.watchSession.mockReturnValue(
            stream([
                turnStarted(1, "u-branch", "u-root", "fork"),
                stepStarted(2, "a-2", "u-branch"),
                text(3, "forked"),
                turnDone(4),
            ]),
        );

        await state().send(target("p1", "m1"), "fork", "u-root");

        expect(rpc.sendInput.mock.lastCall?.[0]).toMatchObject({
            branch: { case: "message", value: "u-root" },
        });
        expect(state().leafId).toBe("a-2");
    });

    it("preserves draft and rolls back optimistic turn when send, steer, or followUp fails", async () => {
        state().setDraft("session-1", "precious prompt");
        rpc.sendInput.mockRejectedValueOnce(new RpcError(ENGINE_DISCONNECTED));

        await expect(
            state().send(target("provider-1", "model-1"), "precious prompt"),
        ).rejects.toThrow("engineDisconnected");

        expect(state().drafts["session-1"]).toBe("precious prompt");
        state().flushDrafts();
        await vi.waitFor(() => {
            expect(rpc.setDraft).toHaveBeenLastCalledWith({
                sessionId: "session-1",
                text: "precious prompt",
            });
        });
        expect(conversation().settledTurns).toEqual([]);
        expect(conversation().liveTurn).toBeNull();
        expect(state().live).toBeNull();
        expect(rpc.watchSession).not.toHaveBeenCalled();

        useActiveSessionStore.setState({ live: openLive([]) });
        state().setDraft("session-1", "steer prompt");
        rpc.sendInput.mockRejectedValueOnce(new Error("steer failed"));
        await expect(
            state().steer(target("p1", "m1"), "steer prompt"),
        ).rejects.toThrow("steer failed");
        expect(state().drafts["session-1"]).toBe("steer prompt");
    });

    it("queues followUp when send is called while streaming and handles steer and an idle session that starts at once", async () => {
        useActiveSessionStore.getState().reset();
        await state().send(target("provider-1", "model-1"), "hi");
        await state().steer(target("provider-1", "model-1"), "hi");
        await state().followUp(target("provider-1", "model-1"), "hi");
        expect(rpc.sendInput).not.toHaveBeenCalled();

        await state().open("session-1");
        useActiveSessionStore.setState({ live: openLive([]) });
        state().setDraft("session-1", "queued draft");

        await state().send(target("p1", "m1"), "ignored branch", "u-other");
        expect(rpc.sendInput).not.toHaveBeenCalled();

        rpc.sendInput.mockResolvedValueOnce({
            messageId: "u-follow",
            disposition: "queuedFollowUp",
        });
        await state().send(target("p1", "m1"), "queued draft");
        expect(state().drafts["session-1"]).toBeUndefined();
        expect(rpc.sendInput).toHaveBeenLastCalledWith({
            sessionId: "session-1",
            content: "queued draft",
            ...target("p1", "m1"),
            delivery: "followUp",
            branch: { case: "activeLeaf" },
        });

        rpc.sendInput.mockResolvedValueOnce({
            messageId: "u-steer",
            disposition: "queuedSteer",
        });
        await state().steer(target("p1", "m1"), "steer now");
        expect(rpc.sendInput).toHaveBeenLastCalledWith({
            sessionId: "session-1",
            content: "steer now",
            ...target("p1", "m1"),
            delivery: "steer",
            branch: { case: "activeLeaf" },
        });

        useActiveSessionStore.setState({ live: null });
        rpc.sendInput.mockResolvedValueOnce({
            messageId: "u-started",
            disposition: "started",
        });
        rpc.watchSession.mockReturnValueOnce(
            stream([
                turnStarted(1, "u-started", undefined, "race start"),
                stepStarted(2, "a-started", "u-started"),
                text(3, "ran immediately"),
                turnDone(4),
            ]),
        );
        await state().followUp(target("p1", "m1"), "race start");
        expect(rpc.watchSession).toHaveBeenCalledWith(
            { sessionId: "session-1", afterSeq: 0, epoch: 0 },
            expect.anything(),
        );
        expect(state().leafId).toBe("a-started");
    });

    it("atomically creates a session, adopts request choices, and starts the first turn via startNewSession", async () => {
        localStorage.setItem(
            "lemma.request",
            JSON.stringify({ webSearchMode: "off", params: {} }),
        );
        state().setDraft("", "hello world");
        rpc.createSession.mockResolvedValueOnce(
            wireSession({ id: "s-new", title: "", directory: "/work" }),
        );
        rpc.watchSession.mockReturnValueOnce(
            stream([
                turnStarted(1, "u-new", undefined, "hello world"),
                stepStarted(2, "a-new", "u-new"),
                text(3, "welcome"),
                turnDone(4),
            ]),
        );

        const started = await state().startNewSession({
            directory: "/work",
            target: target("p1", "m1"),
            content: "hello world",
        });
        expect(started.sessionId).toBe("s-new");
        expect(state().sessionId).toBe("s-new");
        expect(state().loadState).toEqual({ status: "ready" });
        expect(state().drafts[""]).toBeUndefined();
        expect(state().drafts["s-new"]).toBeUndefined();
        expect(localStorage.getItem("lemma.request.s-new")).not.toBeNull();

        await started.turn;
        expect(replyText(conversation().settledTurns[0])).toBe("welcome");
    });

    it("tracks reconnecting across broken watchSession resume with (afterSeq, epoch)", async () => {
        vi.useFakeTimers();
        rpc.watchSession
            .mockReturnValueOnce(
                stream(
                    [
                        turnStarted(1, "user-msg"),
                        stepStarted(2, "assistant-1", "user-msg"),
                        text(3, "Hel"),
                    ],
                    new RpcError(ENGINE_DISCONNECTED),
                ),
            )
            .mockReturnValueOnce(stream([text(4, "lo"), turnDone(5)]));

        const sending = state().send(target("provider-1", "model-1"), "hi");
        await vi.waitFor(() => {
            expect(state().live?.reconnecting).toBe(true);
        });
        await vi.advanceTimersByTimeAsync(500);
        await sending;

        expect(rpc.watchSession.mock.lastCall?.[0]).toEqual({
            sessionId: "session-1",
            afterSeq: 3,
            epoch: 1,
        });
        expect(state().live).toBeNull();
        const reply = conversation().settledTurns.at(-1)?.finalReply;
        expect(reply?.status).toBe("done");
        expect(replyText(conversation().settledTurns.at(-1))).toBe("Hello");
    });

    it("ends the turn with the engine's failure when it refuses the watch", async () => {
        rpc.watchSession.mockClear();
        rpc.watchSession.mockImplementation(() => ({
            [Symbol.asyncIterator]: () => ({
                next: () =>
                    Promise.reject(
                        new RpcError({
                            reason: "session_not_found",
                            detail: "",
                        }),
                    ),
            }),
        }));

        await state().send(target("p1", "m1"), "watch a deleted session");

        expect(rpc.watchSession).toHaveBeenCalledOnce();
        expect(state().live).toBeNull();
        expect(conversation().settledTurns.at(-1)?.finalReply).toMatchObject({
            status: "error",
        });
        expect(
            conversation().settledTurns.at(-1)?.finalReply?.failure,
        ).toMatchObject({ reason: "session_not_found" });
    });

    it("aborts via abortSession and ignores mid-stream session switch", async () => {
        rpc.watchSession.mockImplementation((_req, signal) =>
            untilAborted(
                [
                    turnStarted(1, "user-msg"),
                    stepStarted(2, "a-1", "user-msg"),
                    text(3, "partial"),
                ],
                signal,
            ),
        );

        const sending = state().send(target("provider-1", "model-1"), "hi");
        await vi.waitFor(() => {
            expect(replyText(conversation().liveTurn)).toBe("partial");
        });
        await state().abort();
        await sending;
        expect(rpc.abortSession).toHaveBeenCalledWith({
            sessionId: "session-1",
        });
        expect(conversation().settledTurns.at(-1)?.finalReply?.status).toBe(
            "aborted",
        );

        await state().abort();

        rpc.watchSession.mockImplementation((_req, signal) =>
            untilAborted([turnStarted(1, "user-msg")], signal),
        );
        rpc.listMessages.mockResolvedValueOnce(
            treeResponse([{ id: "other-1", role: "user" }], "other-1"),
        );
        const switched = state().send(target("provider-1", "model-1"), "hi");
        await vi.waitFor(() => {
            expect(rpc.watchSession).toHaveBeenCalled();
        });
        await state().open("session-2");
        await switched;

        expect(state()).toMatchObject({ sessionId: "session-2", live: null });
        expect(conversation().liveTurn).toBeNull();
        expect(conversation().settledTurns.map((t) => t.id)).toEqual([
            "other-1",
        ]);
    });
});

const setupTree = async () => {
    rpc.listMessages.mockResolvedValue(
        treeResponse(
            [
                { id: "u1", role: "user", blocks: textBlocks("first q") },
                {
                    id: "a1",
                    parentId: "u1",
                    role: "assistant",
                    blocks: textBlocks("first a"),
                },
                {
                    id: "u2",
                    parentId: "a1",
                    role: "user",
                    blocks: textBlocks("second q"),
                },
                {
                    id: "a2",
                    parentId: "u2",
                    role: "assistant",
                    blocks: textBlocks("second a"),
                },
                {
                    id: "u-alt",
                    parentId: "a1",
                    role: "user",
                    blocks: textBlocks("alt q"),
                },
            ],
            "a2",
        ),
    );
    await state().open("session-1");
};

describe("branching, rewind, and labeling", () => {
    it("switches active leaf and ignores stale or closed-session calls", async () => {
        await state().switchLeaf("a1");
        expect(rpc.setSessionLeaf).not.toHaveBeenCalled();

        await setupTree();
        rpc.setSessionLeaf.mockResolvedValue({});

        await state().switchLeaf("a1");
        expect(rpc.setSessionLeaf).toHaveBeenCalledWith({
            sessionId: "session-1",
            leafId: "a1",
        });
        expect(state().leafId).toBe("a1");
        expect(conversation().settledTurns.map((t) => t.id)).toEqual(["u1"]);

        await state().switchLeaf(undefined);
        expect(rpc.setSessionLeaf).toHaveBeenLastCalledWith({
            sessionId: "session-1",
        });
        expect(conversation().settledTurns).toEqual([]);

        useActiveSessionStore.setState({ live: openLive([]) });
        rpc.setSessionLeaf.mockClear();
        await state().switchLeaf("a1");
        expect(rpc.setSessionLeaf).not.toHaveBeenCalled();
        useActiveSessionStore.setState({ live: null });

        const pending = Promise.withResolvers<unknown>();
        rpc.setSessionLeaf.mockReturnValueOnce(pending.promise);
        const switching = state().switchLeaf("a2");
        rpc.listMessages.mockResolvedValueOnce(treeResponse([]));
        await state().open("session-2");
        pending.resolve({});
        await switching;
        expect(state().sessionId).toBe("session-2");
    });

    it("rewinds to a user message, preserves backupSettledTurns, cancels, or sends branch", async () => {
        useActiveSessionStore.getState().reset();
        state().startRewind("u1");
        state().cancelRewind();

        await setupTree();
        const turn1Ref = conversation().settledTurns[0];
        state().cancelRewind();
        state().startRewind("missing");
        state().startRewind("a1");
        expect(state().rewind).toBeNull();

        state().startRewind("u2");
        expect(state().rewind).toMatchObject({
            backupLeafId: "a2",
            parentId: "a1",
            previousDraft: "",
        });
        expect(state().leafId).toBe("a1");
        expect(conversation().settledTurns).toEqual([turn1Ref]);
        expect(conversation().settledTurns[0]).toBe(turn1Ref);

        state().startRewind("u1");
        expect(state().rewind).toMatchObject({
            backupLeafId: "a2",
            parentId: undefined,
            previousDraft: "",
        });
        expect(conversation().settledTurns).toEqual([]);

        state().cancelRewind();
        expect(state().rewind).toBeNull();
        expect(state().leafId).toBe("a2");
        expect(conversation().settledTurns.map((t) => t.id)).toEqual([
            "u1",
            "u2",
        ]);

        state().startRewind("u-alt");
        expect(state().leafId).toBe("a1");
        expect(conversation().settledTurns.map((t) => t.id)).toEqual(["u1"]);
        state().cancelRewind();

        state().startRewind("u1");
        rpc.watchSession.mockReturnValue(
            stream([
                turnStarted(1, "u-new", ""),
                stepStarted(2, "a-new", "u-new"),
                turnDone(3),
            ]),
        );
        await state().send(target("p1", "m1"), "edited q");
        expect(rpc.sendInput.mock.lastCall?.[0]).toMatchObject({
            branch: { case: "root" },
        });
        expect(state().rewind).toBeNull();

        useActiveSessionStore.setState({ live: openLive([]) });
        state().startRewind("u1");
        expect(state().rewind).toBeNull();
    });

    it("labels messages while keeping unaffected ConversationTurn references identical", async () => {
        await state().labelMessage("u1", "pin");
        expect(rpc.setMessageLabel).not.toHaveBeenCalled();

        await setupTree();
        const turn1Ref = conversation().settledTurns[0];
        rpc.setMessageLabel.mockResolvedValueOnce(
            wireMessage({ id: "u2", role: "user", label: "pinned" }),
        );
        await state().labelMessage("u2", "pinned");
        expect(state().messages.find((m) => m.id === "u2")?.label).toBe(
            "pinned",
        );
        expect(conversation().settledTurns[0]).toBe(turn1Ref);
        expect(conversation().settledTurns[1]?.userMessage.label).toBe(
            "pinned",
        );

        rpc.setMessageLabel.mockResolvedValueOnce(
            wireMessage({ id: "a2", role: "assistant", label: "ans-pinned" }),
        );
        await state().labelMessage("a2", "ans-pinned");
        expect(conversation().settledTurns[1]?.finalReply?.label).toBe(
            "ans-pinned",
        );

        rpc.setMessageLabel.mockResolvedValueOnce(
            wireMessage({ id: "u2", role: "user" }),
        );
        await state().labelMessage("u2", "");
        expect(
            state().messages.find((m) => m.id === "u2")?.label,
        ).toBeUndefined();

        const pending = Promise.withResolvers<Message>();
        rpc.setMessageLabel.mockReturnValueOnce(pending.promise);
        const labeling = state().labelMessage("u1", "late");
        rpc.listMessages.mockResolvedValueOnce(treeResponse([]));
        await state().open("session-2");
        pending.resolve(wireMessage({ id: "u1", role: "user", label: "late" }));
        await labeling;
        expect(state().sessionId).toBe("session-2");
    });
});

describe("drafts", () => {
    it("loads the stored draft of an empty composer and keeps a local draft over a stored copy", async () => {
        rpc.getDraft
            .mockResolvedValueOnce("stored")
            .mockResolvedValueOnce("older copy");

        await state().loadDraft("load-empty");
        state().setDraft("load-local", "local");
        state().flushDrafts();
        await state().loadDraft("load-local");

        expect(state().drafts["load-empty"]).toBe("stored");
        expect(state().drafts["load-local"]).toBe("local");
        expect(rpc.getDraft.mock.calls).toEqual([
            [{ sessionId: "load-empty" }],
            [{ sessionId: "load-local" }],
        ]);
    });

    it("isolates drafts per session and restores pre-rewind draft on cancel", async () => {
        state().setDraft("", "home draft");
        state().setDraft("s1", "s1 draft");
        state().setDraft("s1", "");
        state().setDraft("s2", "s2 draft");
        expect(state().drafts).toEqual({ "": "home draft", s2: "s2 draft" });

        localStorage.setItem("lemma.request.s2", "{}");
        forgetSession("s2");
        forgetSession("missing");
        expect(localStorage.getItem("lemma.request.s2")).toBeNull();
        expect(state().drafts).toEqual({ "": "home draft" });

        rpc.listMessages.mockResolvedValueOnce(
            treeResponse(
                [
                    { id: "u1", role: "user", blocks: textBlocks("first q") },
                    {
                        id: "a1",
                        parentId: "u1",
                        role: "assistant",
                        blocks: textBlocks("r1"),
                    },
                    {
                        id: "u2",
                        parentId: "a1",
                        role: "user",
                        blocks: textBlocks("second q"),
                    },
                ],
                "u2",
            ),
        );
        await state().open("s-rewind");
        state().setDraft("s-rewind", "unsent thought");
        state().startRewind("u2");
        expect(state().drafts["s-rewind"]).toBe("second q");
        state().startRewind("u1");
        expect(state().drafts["s-rewind"]).toBe("first q");
        state().cancelRewind();
        expect(state().drafts["s-rewind"]).toBe("unsent thought");
    });

    it("keeps newly typed drafts across sendInput failure and reloads snapshots on watch reset", async () => {
        rpc.listMessages.mockResolvedValueOnce(treeResponse([]));
        await state().open("s-draft");
        state().setDraft("s-draft", "initial prompt");
        const sendGate = Promise.withResolvers<never>();
        rpc.sendInput.mockReturnValueOnce(sendGate.promise);
        const sending = state().send(target("p1", "m1"), "initial prompt");
        state().setDraft("s-draft", "typed while sending");
        sendGate.reject(new RpcError(ENGINE_DISCONNECTED));
        await expect(sending).rejects.toThrow("engineDisconnected");
        expect(state().drafts["s-draft"]).toBe("typed while sending");

        rpc.sendInput.mockResolvedValue({
            messageId: "u1",
            disposition: "started",
        });
        rpc.listMessages.mockResolvedValueOnce(
            treeResponse(
                [
                    {
                        id: "u-snap",
                        role: "user",
                        blocks: textBlocks("reloaded q"),
                    },
                ],
                "u-snap",
            ),
        );
        rpc.watchSession.mockReturnValueOnce({
            async *[Symbol.asyncIterator]() {
                await Promise.resolve();
                yield wireFrame([], { epoch: 2, reset: true });
            },
        });
        await state().send(target("p1", "m1"), "trigger reset");
        expect(conversation().settledTurns.map((t) => t.id)).toEqual([
            "u-snap",
        ]);

        const staleList = Promise.withResolvers<ListMessagesReply>();
        rpc.listMessages.mockReturnValueOnce(staleList.promise);
        const listedBefore = rpc.listMessages.mock.calls.length;
        rpc.watchSession.mockReturnValueOnce({
            async *[Symbol.asyncIterator]() {
                await Promise.resolve();
                yield wireFrame([], { epoch: 3, reset: true });
            },
        });
        const resetTurn = state().send(target("p1", "m1"), "stale reset");
        await vi.waitFor(() => {
            expect(rpc.listMessages).toHaveBeenCalledTimes(listedBefore + 1);
        });
        rpc.listMessages.mockResolvedValueOnce(treeResponse([]));
        const opening = state().open("s-other");
        staleList.resolve(treeResponse([]));
        await resetTurn;
        await opening;
        expect(state().sessionId).toBe("s-other");

        vi.useFakeTimers();
        rpc.watchSession.mockClear();
        rpc.watchSession.mockImplementation(() => ({
            [Symbol.asyncIterator]: () => ({
                next: () => Promise.reject(new RpcError(ENGINE_DISCONNECTED)),
            }),
        }));
        const failingWatch = state().send(target("p1", "m1"), "drop all");
        await vi.advanceTimersByTimeAsync(500 + 1000 + 2000 + 4000);
        expect(rpc.watchSession).toHaveBeenCalledTimes(5);
        expect(state().live?.reconnecting).toBe(true);
        await state().abort();
        await failingWatch;
        expect(state().live).toBeNull();
        vi.useRealTimers();
    });
});
