import { create } from "@bufbuild/protobuf";
import type { MessageInitShape } from "@bufbuild/protobuf";
import { timestampFromDate } from "@bufbuild/protobuf/wkt";
import { Code, ConnectError } from "@connectrpc/connect";
import { afterEach, beforeEach, describe, expect, it, vi } from "vitest";

import {
    InputDelivery,
    InputDisposition,
    RequestOptionsSchema,
    SessionEventSchema,
    WebSearchMode,
} from "@/gen/lemma/v1/agent_pb";
import type { SessionEvent } from "@/gen/lemma/v1/agent_pb";
import {
    ListMessagesResponseSchema,
    MessageSchema,
    MessageStatus,
    SetMessageLabelResponseSchema,
} from "@/gen/lemma/v1/session_pb";
import type { ListMessagesResponse } from "@/gen/lemma/v1/session_pb";

import {
    beginCreatedSession,
    forgetSession,
    useActiveSessionStore,
} from "./store";
import type { TurnTarget } from "./turn-target";

const target = (providerId: string, model: string): TurnTarget => ({
    providerId,
    model,
    webSearchMode: WebSearchMode.TOOL,
    options: create(RequestOptionsSchema),
});

interface StreamResponse {
    event?: SessionEvent | undefined;
}

type Stream = AsyncIterable<StreamResponse>;

type EventKind = NonNullable<
    MessageInitShape<typeof SessionEventSchema>["kind"]
>;

type MessageInit = NonNullable<
    MessageInitShape<typeof ListMessagesResponseSchema>["messages"]
>[number];

const rpc = vi.hoisted(() => ({
    listMessages:
        vi.fn<(req: { sessionId: string }) => Promise<ListMessagesResponse>>(),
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
            }) => Promise<{
                message?: { label?: string | undefined } | undefined;
            }>
        >(),
    sendInput:
        vi.fn<
            (
                req: {
                    sessionId: string;
                    content: string;
                    providerId: string;
                    model: string;
                    delivery: InputDelivery;
                    parentId?: string;
                },
                options?: { signal?: AbortSignal },
            ) => Promise<{ messageId: string; disposition: InputDisposition }>
        >(),
    watchSession:
        vi.fn<
            (
                req: { sessionId: string; afterSeq: bigint },
                options: { signal: AbortSignal },
            ) => Stream
        >(),
    abortSession: vi.fn<(req: { sessionId: string }) => Promise<unknown>>(),
}));

vi.mock("@/rpc/clients", () => ({
    agentClient: {
        sendInput: rpc.sendInput,
        watchSession: rpc.watchSession,
        abortSession: rpc.abortSession,
    },
    sessionClient: {
        listMessages: rpc.listMessages,
        setSessionLeaf: rpc.setSessionLeaf,
        setMessageLabel: rpc.setMessageLabel,
    },
}));

const event = (seq: bigint, kind: EventKind): StreamResponse => ({
    event: create(SessionEventSchema, { seq, kind }),
});

const turnStarted = (
    seq: bigint,
    messageId: string,
    parentId?: string,
    content = "hi",
) =>
    event(seq, {
        case: "turnStarted",
        value: {
            messageId,
            content,
            providerId: "p1",
            model: "m1",
            ...(parentId === undefined ? {} : { parentId }),
        },
    });
const stepStarted = (seq: bigint, messageId: string, parentId: string) =>
    event(seq, {
        case: "stepStarted",
        value: { messageId, parentId, providerId: "p1", model: "m1" },
    });
const text = (seq: bigint, content: string, blockIndex = 0) =>
    event(seq, {
        case: "blockDelta",
        value: { blockIndex, part: { case: "text", value: { content } } },
    });
const thinking = (seq: bigint, content: string, blockIndex = 0) =>
    event(seq, {
        case: "blockDelta",
        value: { blockIndex, part: { case: "thinking", value: { content } } },
    });
const turnDone = (seq: bigint) => event(seq, { case: "turnDone", value: {} });

const textBlocks = (value: string) => [
    { kind: { case: "text" as const, value: { text: value } } },
];

async function* stream(
    events: StreamResponse[],
    failure?: Error,
): AsyncGenerator<StreamResponse> {
    await Promise.resolve();
    yield* events;
    if (failure !== undefined) {
        throw failure;
    }
}

async function* untilAborted(
    events: StreamResponse[],
    signal: AbortSignal,
): AsyncGenerator<StreamResponse> {
    yield* stream(events);
    const aborted = Promise.withResolvers<never>();
    const reject = () => {
        aborted.reject(new ConnectError("aborted", Code.Canceled));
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
) =>
    create(ListMessagesResponseSchema, {
        messages,
        ...(leafId === undefined ? {} : { leafId }),
        ...(activeMessageId === undefined ? {} : { activeMessageId }),
    });

const state = () => useActiveSessionStore.getState();

beforeEach(() => {
    useActiveSessionStore.getState().reset();
    vi.resetAllMocks();
    rpc.sendInput.mockResolvedValue({
        messageId: "user-msg",
        disposition: InputDisposition.STARTED,
    });
});

afterEach(() => {
    vi.useRealTimers();
});

describe("open", () => {
    it("loads full tree oldest first, hydrates tools and details, and derives active path", async () => {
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
                        status: MessageStatus.DONE,
                        blocks: [
                            {
                                kind: {
                                    case: "toolCall",
                                    value: { id: "call-1", name: "read_file" },
                                },
                            },
                            {
                                kind: {
                                    case: "toolCall",
                                    value: { id: "call-2", name: "bash" },
                                },
                            },
                        ],
                    },
                    {
                        id: "tool-1",
                        parentId: "assistant-1",
                        role: "tool",
                        blocks: textBlocks("file contents"),
                        toolResult: {
                            toolCallId: "call-1",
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

        expect(rpc.listMessages).toHaveBeenCalledWith({
            sessionId: "session-1",
        });
        expect(state().treeMessages).toHaveLength(4);
        expect(state().leafId).toBe("tool-1");
        expect(state().items.map((item) => item.id)).toEqual([
            "user-1",
            "assistant-1",
            "tool-1",
        ]);
        expect(state().items[1]?.toolCalls).toMatchObject([
            {
                id: "call-1",
                output: "file contents",
                details: '{"path":"a.txt"}',
                isError: true,
            },
            { id: "call-2", output: "", details: "" },
        ]);
    });

    it("handles empty leafId and ignores stale responses after switching session", async () => {
        const first = Promise.withResolvers<ListMessagesResponse>();
        rpc.listMessages
            .mockReturnValueOnce(first.promise)
            .mockResolvedValueOnce(treeResponse([], ""));

        const openingFirst = state().open("session-1");
        await state().open("session-2");
        first.resolve(
            treeResponse(
                [{ id: "u1", role: "user", blocks: textBlocks("stale") }],
                "u1",
            ),
        );
        await openingFirst;

        expect(state().sessionId).toBe("session-2");
        expect(state().leafId).toBeUndefined();
        expect(state().items).toEqual([]);
    });

    it("automatically watches activeMessageId on open and avoids duplicate watchers", async () => {
        const ts = timestampFromDate(new Date(1000));
        rpc.listMessages
            .mockResolvedValueOnce(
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
                        {
                            id: "a1",
                            parentId: "u1",
                            role: "assistant",
                            providerId: "p1",
                            model: "m1",
                            blocks: textBlocks("par"),
                            status: MessageStatus.DONE,
                        },
                    ],
                    "a1",
                    "u1",
                ),
            )
            .mockResolvedValueOnce(
                treeResponse([{ id: "u1", role: "user" }], "u1", "u1"),
            )
            .mockResolvedValueOnce(
                treeResponse(
                    [
                        { id: "u0", role: "user", blocks: textBlocks("old") },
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
                        },
                        {
                            id: "a1",
                            parentId: "u1",
                            role: "assistant",
                            blocks: textBlocks("partial done"),
                            status: MessageStatus.DONE,
                        },
                    ],
                    "a1",
                ),
            );
        rpc.watchSession.mockImplementation((_req, { signal }) =>
            untilAborted(
                [
                    turnStarted(1n, "u1", "a0", "live q"),
                    stepStarted(2n, "a1", "u1"),
                    text(3n, "partial done"),
                ],
                signal,
            ),
        );
        rpc.abortSession.mockResolvedValue({});
        const opening = state().open("session-1");
        await vi.waitFor(() => {
            expect(state().streaming).toBe(true);
            expect(state().items.at(-1)?.content).toBe("partial done");
        });

        await state().open("session-1");
        expect(rpc.watchSession).toHaveBeenCalledTimes(1);

        await state().abort();
        await opening;
        expect(state().streaming).toBe(false);
    });

    it("watches activeMessageId even when user message is absent from listMessages", async () => {
        rpc.listMessages
            .mockResolvedValueOnce(treeResponse([], undefined, "u-missing"))
            .mockResolvedValueOnce(
                treeResponse(
                    [
                        {
                            id: "u-missing",
                            role: "user",
                            blocks: textBlocks("hi"),
                        },
                        {
                            id: "a1",
                            parentId: "u-missing",
                            role: "assistant",
                            blocks: textBlocks("ok"),
                        },
                    ],
                    "a1",
                ),
            );
        rpc.watchSession.mockReturnValue(
            stream([
                turnStarted(1n, "u-missing", undefined, "hi"),
                stepStarted(2n, "a1", "u-missing"),
                text(3n, "ok"),
                turnDone(4n),
            ]),
        );

        await state().open("session-1");

        expect(rpc.watchSession.mock.lastCall?.[0]).toEqual({
            sessionId: "session-1",
            afterSeq: 0n,
        });
        expect(state().leafId).toBe("a1");
        expect(state().items.map((m) => m.id)).toEqual(["u-missing", "a1"]);
    });
});

describe("send, steer, and followUp", () => {
    beforeEach(async () => {
        rpc.listMessages.mockResolvedValue(treeResponse([]));
        await state().open("session-1");
    });

    it("streams ordered blocks, live tool output, and reloads DB tree", async () => {
        const settled = treeResponse(
            [
                {
                    id: "user-msg",
                    role: "user",
                    blocks: textBlocks("what is in a?"),
                },
                {
                    id: "assistant-1",
                    parentId: "user-msg",
                    role: "assistant",
                    providerId: "provider-1",
                    model: "model-1",
                    blocks: [
                        {
                            kind: {
                                case: "thinking",
                                value: { thinking: "let me look" },
                            },
                        },
                        {
                            kind: {
                                case: "toolCall",
                                value: {
                                    id: "call-1",
                                    name: "bash",
                                    arguments: '{"command":"cat a"}',
                                },
                            },
                        },
                    ],
                },
                {
                    id: "tool-1",
                    parentId: "assistant-1",
                    role: "tool",
                    blocks: textBlocks("A"),
                    toolResult: {
                        toolCallId: "call-1",
                        isError: false,
                        details: '{"exit_code":0,"stdout":"A"}',
                    },
                },
                {
                    id: "assistant-2",
                    parentId: "tool-1",
                    role: "assistant",
                    blocks: textBlocks("It says A."),
                    status: MessageStatus.DONE,
                },
            ],
            "assistant-2",
        );
        rpc.listMessages.mockResolvedValueOnce(settled);
        rpc.watchSession.mockReturnValue(
            stream([
                turnStarted(1n, "user-msg", undefined, "what is in a?"),
                stepStarted(2n, "assistant-1", "user-msg"),
                thinking(3n, "let me look", 0),
                event(4n, {
                    case: "toolCallStarted",
                    value: {
                        blockIndex: 1,
                        callId: "call-1",
                        name: "bash",
                        arguments: '{"command":"cat a"}',
                    },
                }),
                event(5n, {
                    case: "toolCallUpdated",
                    value: { callId: "call-1", outputDelta: "A" },
                }),
                event(6n, {
                    case: "toolCallFinished",
                    value: {
                        callId: "call-1",
                        content: "A",
                        isError: false,
                        details: '{"exit_code":0,"stdout":"A"}',
                    },
                }),
                stepStarted(7n, "assistant-2", "tool-1"),
                text(8n, "It says A.", 0),
                turnDone(9n),
            ]),
        );

        await state().send(target("provider-1", "model-1"), "what is in a?");

        expect(rpc.sendInput.mock.lastCall?.[0]).toEqual({
            sessionId: "session-1",
            content: "what is in a?",
            ...target("provider-1", "model-1"),
            delivery: InputDelivery.START,
        });
        expect(state().leafId).toBe("assistant-2");
        expect(state().treeMessages.map((m) => m.id)).toEqual([
            "user-msg",
            "assistant-1",
            "tool-1",
            "assistant-2",
        ]);
        expect(state().items[1]?.toolCalls[0]).toMatchObject({
            id: "call-1",
            output: "A",
            details: '{"exit_code":0,"stdout":"A"}',
            isError: false,
        });
        expect(state().streaming).toBe(false);
    });

    it("supports explicitParentId for root and UUID branches and swallows reload error", async () => {
        rpc.watchSession.mockReturnValue(
            stream([
                turnStarted(1n, "u-root", ""),
                stepStarted(2n, "a-1", "u-root"),
                text(3n, "hi"),
                turnDone(4n),
            ]),
        );
        rpc.listMessages.mockRejectedValueOnce(new Error("reload hiccup"));

        await state().send(target("p1", "m1"), "new root", "");

        expect(rpc.sendInput.mock.lastCall?.[0]).toEqual({
            sessionId: "session-1",
            content: "new root",
            ...target("p1", "m1"),
            delivery: InputDelivery.START,
            parentId: "",
        });
        expect(state().items.map((m) => m.id)).toEqual(["u-root", "a-1"]);

        rpc.listMessages.mockResolvedValueOnce(
            treeResponse(
                [
                    {
                        id: "u-root",
                        role: "user",
                        blocks: textBlocks("new root"),
                    },
                    {
                        id: "u-branch",
                        parentId: "u-root",
                        role: "user",
                        blocks: textBlocks("fork"),
                    },
                    {
                        id: "a-2",
                        parentId: "u-branch",
                        role: "assistant",
                        blocks: textBlocks("forked"),
                    },
                ],
                "a-2",
            ),
        );
        rpc.watchSession.mockReturnValue(
            stream([
                turnStarted(1n, "u-branch", "u-root", "fork"),
                stepStarted(2n, "a-2", "u-branch"),
                text(3n, "forked"),
                turnDone(4n),
            ]),
        );

        await state().send(target("p1", "m1"), "fork", "u-root");

        expect(rpc.sendInput.mock.lastCall?.[0]).toMatchObject({
            parentId: "u-root",
        });
        expect(state().leafId).toBe("a-2");
    });

    it("queues followUp when send is called while streaming and handles steer and STARTED fallback", async () => {
        useActiveSessionStore.getState().reset();
        await state().send(target("provider-1", "model-1"), "hi");
        await state().steer(target("provider-1", "model-1"), "hi");
        await state().followUp(target("provider-1", "model-1"), "hi");
        expect(rpc.sendInput).not.toHaveBeenCalled();

        await state().open("session-1");
        useActiveSessionStore.setState({ streaming: true });
        state().setDraft("session-1", "queued draft");

        await state().send(target("p1", "m1"), "ignored branch", "u-other");
        expect(rpc.sendInput).not.toHaveBeenCalled();

        rpc.sendInput.mockResolvedValueOnce({
            messageId: "u-follow",
            disposition: InputDisposition.QUEUED_FOLLOW_UP,
        });
        await state().send(target("p1", "m1"), "queued draft");
        expect(state().drafts["session-1"]).toBeUndefined();
        expect(rpc.sendInput).toHaveBeenLastCalledWith({
            sessionId: "session-1",
            content: "queued draft",
            ...target("p1", "m1"),
            delivery: InputDelivery.FOLLOW_UP,
        });

        rpc.sendInput.mockResolvedValueOnce({
            messageId: "u-steer",
            disposition: InputDisposition.QUEUED_STEER,
        });
        await state().steer(target("p1", "m1"), "steer now");
        expect(rpc.sendInput).toHaveBeenLastCalledWith({
            sessionId: "session-1",
            content: "steer now",
            ...target("p1", "m1"),
            delivery: InputDelivery.STEER,
        });

        useActiveSessionStore.setState({ streaming: false });
        rpc.sendInput.mockResolvedValueOnce({
            messageId: "u-started",
            disposition: InputDisposition.STARTED,
        });
        rpc.watchSession.mockReturnValueOnce(
            stream([
                turnStarted(1n, "u-started", undefined, "race start"),
                stepStarted(2n, "a-started", "u-started"),
                text(3n, "ran immediately"),
                turnDone(4n),
            ]),
        );
        rpc.listMessages.mockResolvedValueOnce(
            treeResponse(
                [
                    {
                        id: "u-started",
                        role: "user",
                        blocks: textBlocks("race start"),
                    },
                    {
                        id: "a-started",
                        parentId: "u-started",
                        role: "assistant",
                        blocks: textBlocks("ran immediately"),
                    },
                ],
                "a-started",
            ),
        );
        await state().followUp(target("p1", "m1"), "race start");
        expect(rpc.watchSession).toHaveBeenCalledWith(
            { sessionId: "session-1", afterSeq: 0n },
            expect.anything(),
        );
        expect(state().leafId).toBe("a-started");
    });

    it("shows failure when sendInput fails before watchSession starts", async () => {
        rpc.sendInput.mockRejectedValueOnce(
            new ConnectError("offline", Code.Unavailable),
        );

        await state().send(target("provider-1", "model-1"), "hi");

        expect(state().items.at(-1)).toMatchObject({
            status: "error",
            error: "Connection failed, try again",
        });
        expect(rpc.watchSession).not.toHaveBeenCalled();
    });

    it("tracks reconnectingOffset across broken watchSession resume with afterSeq", async () => {
        vi.useFakeTimers();
        rpc.watchSession
            .mockReturnValueOnce(
                stream(
                    [
                        turnStarted(1n, "user-msg"),
                        stepStarted(2n, "assistant-1", "user-msg"),
                        text(3n, "Hel"),
                    ],
                    new ConnectError("reset", Code.Unavailable),
                ),
            )
            .mockReturnValueOnce(stream([text(4n, "lo"), turnDone(5n)]));
        rpc.listMessages.mockResolvedValueOnce(
            treeResponse(
                [
                    { id: "user-msg", role: "user", blocks: textBlocks("hi") },
                    {
                        id: "assistant-1",
                        parentId: "user-msg",
                        role: "assistant",
                        blocks: textBlocks("Hello"),
                        status: MessageStatus.DONE,
                    },
                ],
                "assistant-1",
            ),
        );

        const sending = state().send(target("provider-1", "model-1"), "hi");
        await vi.waitFor(() => {
            expect(state().reconnectingOffset).toBe(3);
        });
        await vi.advanceTimersByTimeAsync(500);
        await sending;

        expect(rpc.watchSession.mock.lastCall?.[0]).toEqual({
            sessionId: "session-1",
            afterSeq: 3n,
        });
        expect(state().reconnectingOffset).toBeNull();
        expect(state().items.at(-1)).toMatchObject({
            content: "Hello",
            status: "done",
        });
    });

    it("gives up after three watchSession reconnect attempts and drops stale reloads", async () => {
        vi.useFakeTimers();
        const reset = new ConnectError("reset", Code.Unavailable);
        rpc.watchSession
            .mockReturnValueOnce(
                stream(
                    [
                        turnStarted(1n, "user-msg"),
                        stepStarted(2n, "assistant-1", "user-msg"),
                    ],
                    reset,
                ),
            )
            .mockImplementation(() => stream([], reset));

        const sending = state().send(target("provider-1", "model-1"), "hi");
        await vi.advanceTimersByTimeAsync(500 + 1000 + 1500);
        await sending;

        expect(rpc.watchSession).toHaveBeenCalledTimes(4);
        expect(state().items.at(-1)).toMatchObject({ status: "error" });
        expect(state().reconnectingOffset).toBeNull();

        vi.useRealTimers();
        const reload = Promise.withResolvers<ListMessagesResponse>();
        rpc.watchSession.mockReturnValueOnce(
            stream([turnStarted(1n, "user-msg"), turnDone(2n)]),
        );
        rpc.listMessages
            .mockReturnValueOnce(reload.promise)
            .mockResolvedValueOnce(treeResponse([]));

        const finishing = state().send(target("provider-1", "model-1"), "hi");
        await vi.waitFor(() => {
            expect(rpc.listMessages).toHaveBeenCalledTimes(2);
        });
        const switching = state().open("session-2");
        reload.resolve(
            treeResponse([{ id: "user-msg", role: "user" }], "user-msg"),
        );
        await Promise.all([finishing, switching]);

        expect(state().items).toEqual([]);
        expect(state().sessionId).toBe("session-2");
    });

    it("aborts via abortSession and ignores mid-stream session switch", async () => {
        rpc.watchSession.mockImplementation((_req, { signal }) =>
            untilAborted(
                [
                    turnStarted(1n, "user-msg"),
                    stepStarted(2n, "a-1", "user-msg"),
                    text(3n, "partial"),
                ],
                signal,
            ),
        );
        rpc.abortSession.mockRejectedValue(new Error("already finished"));

        const sending = state().send(target("provider-1", "model-1"), "hi");
        await vi.waitFor(() => {
            expect(state().items.at(-1)?.content).toBe("partial");
        });
        await state().abort();
        await sending;
        expect(rpc.abortSession).toHaveBeenCalledWith({
            sessionId: "session-1",
        });
        expect(state().items.at(-1)?.status).toBe("aborted");

        await state().abort();

        rpc.watchSession.mockImplementation((_req, { signal }) =>
            untilAborted([turnStarted(1n, "user-msg")], signal),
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

        expect(state()).toMatchObject({
            sessionId: "session-2",
            items: [{ id: "other-1" }],
            streaming: false,
        });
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
        expect(state().items.map((m) => m.id)).toEqual(["u1", "a1"]);

        await state().switchLeaf(undefined);
        expect(rpc.setSessionLeaf).toHaveBeenLastCalledWith({
            sessionId: "session-1",
        });
        expect(state().items).toEqual([]);

        useActiveSessionStore.setState({ streaming: true });
        rpc.setSessionLeaf.mockClear();
        await state().switchLeaf("a1");
        expect(rpc.setSessionLeaf).not.toHaveBeenCalled();
        useActiveSessionStore.setState({ streaming: false });

        const pending = Promise.withResolvers<unknown>();
        rpc.setSessionLeaf.mockReturnValueOnce(pending.promise);
        const switching = state().switchLeaf("a2");
        rpc.listMessages.mockResolvedValueOnce(treeResponse([]));
        await state().open("session-2");
        pending.resolve({});
        await switching;
        expect(state().sessionId).toBe("session-2");
    });

    it("rewinds to a user message, preserves backupLeafId, cancels, or sends branch", async () => {
        useActiveSessionStore.getState().reset();
        state().startRewind("u1");
        state().cancelRewind();

        await setupTree();
        state().cancelRewind();
        state().startRewind("missing");
        state().startRewind("a1");
        expect(state().rewind).toBeNull();

        state().startRewind("u2");
        expect(state().rewind).toEqual({
            backupLeafId: "a2",
            parentId: "a1",
            previousDraft: "",
        });
        expect(state().leafId).toBe("a1");
        expect(state().items.map((m) => m.id)).toEqual(["u1", "a1"]);

        state().startRewind("u1");
        expect(state().rewind).toEqual({
            backupLeafId: "a2",
            parentId: undefined,
            previousDraft: "",
        });
        expect(state().items).toEqual([]);

        state().cancelRewind();
        expect(state().rewind).toBeNull();
        expect(state().leafId).toBe("a2");
        expect(state().items.map((m) => m.id)).toEqual([
            "u1",
            "a1",
            "u2",
            "a2",
        ]);

        state().startRewind("u1");
        rpc.watchSession.mockReturnValue(
            stream([
                turnStarted(1n, "u-new", ""),
                stepStarted(2n, "a-new", "u-new"),
                turnDone(3n),
            ]),
        );
        rpc.listMessages.mockResolvedValueOnce(
            treeResponse(
                [
                    {
                        id: "u-new",
                        role: "user",
                        blocks: textBlocks("edited q"),
                    },
                    {
                        id: "a-new",
                        parentId: "u-new",
                        role: "assistant",
                        blocks: textBlocks("ok"),
                    },
                ],
                "a-new",
            ),
        );
        await state().send(target("p1", "m1"), "edited q");
        expect(rpc.sendInput.mock.lastCall?.[0]).toMatchObject({
            parentId: "",
        });
        expect(state().rewind).toBeNull();

        useActiveSessionStore.setState({ streaming: true });
        state().startRewind("u1");
        expect(state().rewind).toBeNull();
    });

    it("labels messages and patches treeMessages and active items", async () => {
        await state().labelMessage("u1", "pin");
        expect(rpc.setMessageLabel).not.toHaveBeenCalled();

        await setupTree();
        rpc.setMessageLabel.mockResolvedValueOnce(
            create(SetMessageLabelResponseSchema, {
                message: create(MessageSchema, { id: "u2", label: "pinned" }),
            }),
        );
        await state().labelMessage("u2", "pinned");
        expect(state().treeMessages.find((m) => m.id === "u2")?.label).toBe(
            "pinned",
        );
        expect(state().items.find((m) => m.id === "u2")?.label).toBe("pinned");

        rpc.setMessageLabel.mockResolvedValueOnce({});
        await state().labelMessage("u2", "");
        expect(
            state().treeMessages.find((m) => m.id === "u2")?.label,
        ).toBeUndefined();

        const pending = Promise.withResolvers<{ message?: undefined }>();
        rpc.setMessageLabel.mockReturnValueOnce(pending.promise);
        const labeling = state().labelMessage("u1", "late");
        rpc.listMessages.mockResolvedValueOnce(treeResponse([]));
        await state().open("session-2");
        pending.resolve({});
        await labeling;
        expect(state().sessionId).toBe("session-2");
    });
});

describe("drafts and created session seeding", () => {
    it("isolates drafts per session, restores pre-rewind draft on cancel, and seeds created sessions", async () => {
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

        beginCreatedSession("s-created");
        expect(state().sessionId).toBe("s-created");
        expect(state().loadedSessionId).toBe("s-created");
        expect(state().drafts).toEqual({});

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
});
