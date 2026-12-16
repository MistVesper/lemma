import { create } from "@bufbuild/protobuf";
import type { MessageInitShape } from "@bufbuild/protobuf";
import { timestampFromDate } from "@bufbuild/protobuf/wkt";
import { describe, expect, it, vi } from "vitest";

import { InputDelivery, SessionEventSchema } from "@/gen/lemma/v1/agent_pb";
import type { SessionEvent } from "@/gen/lemma/v1/agent_pb";
import {
    MessageRole,
    MessageSchema,
    MessageStatus,
} from "@/gen/lemma/v1/session_pb";

import { deriveBlockSummary } from "./content-blocks";
import { createTurnEventReducer } from "./turn-event-reducer";
import { applyTurnEventPatch } from "./turn-event-slice";
import type {
    LiveStep,
    TurnEventSet,
    TurnEventSlice,
} from "./turn-event-slice";
import type { UiMessage } from "./ui-message";

function baseMsg(
    id: string,
    role: UiMessage["role"],
    patch: Partial<UiMessage> = {},
): UiMessage {
    return {
        id,
        role,
        blocks: [],
        content: "",
        thinking: "",
        status: role === "assistant" ? "streaming" : "done",
        providerId: role === "assistant" ? "provider-1" : "",
        model: role === "assistant" ? "model-1" : "",
        toolCalls: [],
        ...patch,
    };
}

function harness(withUser = false, withLeafCallback = withUser) {
    const state: TurnEventSlice = {
        liveItems: [
            ...(withUser
                ? [
                      baseMsg("user-temp", "user", {
                          parentId: "prev-0",
                          content: "hello",
                          blocks: [{ kind: "text", text: "hello" }],
                          createdAtMs: 100,
                      }),
                  ]
                : []),
            baseMsg("assistant-1", "assistant", {
                parentId: withUser ? "user-temp" : undefined,
            }),
        ],
        currentStep: null,
        queuedInputs: [],
    };
    const completed: UiMessage[][] = [];
    const onUserStarted =
        vi.fn<(messageId: string, parentId?: string) => void>();
    const onLeafChanged = vi.fn<(leafId: string) => void>();
    const set: TurnEventSet = (fn) => {
        const patch = fn(state);
        Object.assign(state, applyTurnEventPatch(state, patch));
        if (patch.completedItems !== undefined) {
            completed.push(patch.completedItems);
        }
    };
    const reducer = createTurnEventReducer({
        set,
        providerId: "provider-1",
        model: "model-1",
        initialId: "assistant-1",
        userPlaceholderId: withUser ? "user-temp" : undefined,
        onUserStarted,
        onLeafChanged: withLeafCallback ? onLeafChanged : undefined,
    });
    return {
        reducer,
        items: () => state.liveItems,
        completed: () => completed,
        currentStep: (): LiveStep => state.currentStep,
        queuedInputs: () => state.queuedInputs,
        onUserStarted,
        onLeafChanged,
    };
}

type Kind = NonNullable<MessageInitShape<typeof SessionEventSchema>["kind"]>;

function at(kind: Kind, milliseconds: number, seq = 1n): SessionEvent {
    return create(SessionEventSchema, {
        seq,
        kind,
        occurredAt: timestampFromDate(new Date(milliseconds)),
    });
}

it("binds placeholders, streams interleaved blocks, messageSettled tool lifecycle, queue updates, and follow-up turns", () => {
    const {
        reducer,
        items,
        completed,
        currentStep,
        queuedInputs,
        onUserStarted,
        onLeafChanged,
    } = harness(true);

    expect(
        reducer.applyEvent(
            at(
                {
                    case: "turnStarted",
                    value: {
                        messageId: "user-1",
                        parentId: "prev-0",
                        content: "hello updated",
                        providerId: "p2",
                        model: "m2",
                    },
                },
                500,
            ),
        ),
    ).toBe(true);
    expect(onUserStarted).toHaveBeenCalledWith("user-1", "prev-0");
    expect(items()[0]).toMatchObject({
        id: "user-1",
        parentId: "prev-0",
        content: "hello updated",
        createdAtMs: 500,
    });
    expect(items()[1]).toMatchObject({
        id: "assistant-1",
        parentId: "user-1",
        providerId: "p2",
        model: "m2",
    });

    reducer.applyEvent(
        at(
            {
                case: "messageSettled",
                value: {
                    message: create(MessageSchema, {
                        id: "user-1",
                        parentId: "prev-0",
                        role: MessageRole.USER,
                        blocks: [
                            {
                                kind: {
                                    case: "text",
                                    value: { text: "hello updated" },
                                },
                            },
                        ],
                    }),
                },
            },
            510,
        ),
    );

    reducer.applyEvent(
        at(
            {
                case: "stepStarted",
                value: {
                    messageId: "a-1",
                    parentId: "user-1",
                    providerId: "p2",
                    model: "m2",
                },
            },
            600,
        ),
    );
    expect(onLeafChanged).toHaveBeenCalledWith("a-1");
    expect(items()[1]).toMatchObject({ id: "a-1", parentId: "user-1" });

    expect(
        reducer.applyEvent(
            at(
                {
                    case: "blockDelta",
                    value: {
                        blockIndex: 0,
                        part: { case: "thinking", value: { content: "hmm" } },
                    },
                },
                1000,
            ),
        ),
    ).toBe(false);
    expect(currentStep()).toEqual({ kind: "thinking" });

    reducer.applyEvent(
        at(
            {
                case: "messageSettled",
                value: {
                    message: create(MessageSchema, {
                        id: "a-1",
                        parentId: "user-1",
                        role: MessageRole.ASSISTANT,
                        providerId: "p2",
                        model: "m2",
                        status: MessageStatus.DONE,
                        blocks: [
                            {
                                kind: {
                                    case: "thinking",
                                    value: { thinking: "hmm" },
                                },
                            },
                            {
                                kind: {
                                    case: "toolCall",
                                    value: {
                                        id: "c1",
                                        name: "read_file",
                                        arguments: "{}",
                                    },
                                },
                            },
                            {
                                kind: {
                                    case: "toolCall",
                                    value: {
                                        id: "c2",
                                        name: "bash",
                                        arguments: "{}",
                                    },
                                },
                            },
                        ],
                    }),
                },
            },
            1500,
        ),
    );
    expect(items()[1]?.status).toBe("streaming");
    expect(items()[1]?.toolCalls).toHaveLength(2);

    reducer.applyEvent(
        at(
            {
                case: "toolCallStarted",
                value: {
                    blockIndex: 1,
                    callId: "c1",
                    name: "read_file",
                    arguments: "{}",
                },
            },
            2000,
        ),
    );
    reducer.applyEvent(
        at(
            {
                case: "toolCallStarted",
                value: {
                    blockIndex: 2,
                    callId: "c2",
                    name: "bash",
                    arguments: "{}",
                },
            },
            2100,
        ),
    );
    expect(
        items()[1]?.blocks.filter((b) => b.kind === "tool_call"),
    ).toHaveLength(2);
    expect(currentStep()).toEqual({ kind: "tool", name: "bash" });

    expect(
        reducer.applyEvent(
            at(
                {
                    case: "toolCallUpdated",
                    value: { callId: "c2", outputDelta: "chunk 1\n" },
                },
                2200,
            ),
        ),
    ).toBe(false);
    reducer.applyEvent(
        at(
            {
                case: "toolCallUpdated",
                value: { callId: "c2", outputDelta: "chunk 2" },
            },
            2300,
        ),
    );
    expect(items()[1]?.toolCalls[1]?.output).toBe("chunk 1\nchunk 2");
    expect(items()[1]?.toolCalls[0]?.output).toBe("");

    reducer.applyEvent(
        at(
            {
                case: "queueUpdated",
                value: {
                    items: [
                        {
                            messageId: "q1",
                            content: "steer me",
                            providerId: "p2",
                            model: "m2",
                            delivery: InputDelivery.STEER,
                        },
                        {
                            messageId: "q2",
                            content: "follow me",
                            providerId: "p2",
                            model: "m2",
                            delivery: InputDelivery.FOLLOW_UP,
                        },
                    ],
                },
            },
            2400,
        ),
    );
    expect(queuedInputs()).toEqual([
        {
            messageId: "q1",
            content: "steer me",
            providerId: "p2",
            model: "m2",
            delivery: "steer",
        },
        {
            messageId: "q2",
            content: "follow me",
            providerId: "p2",
            model: "m2",
            delivery: "follow_up",
        },
    ]);

    reducer.applyEvent(
        at(
            {
                case: "messageSettled",
                value: {
                    message: create(MessageSchema, {
                        id: "t-1",
                        parentId: "a-1",
                        role: MessageRole.TOOL,
                        blocks: [
                            {
                                kind: {
                                    case: "text",
                                    value: { text: "chunk 1\nchunk 2" },
                                },
                            },
                        ],
                        toolResult: {
                            toolCallId: "c2",
                            toolName: "bash",
                            isError: false,
                            details: '{"exit_code":0}',
                        },
                    }),
                },
            },
            2500,
        ),
    );
    expect(currentStep()).toEqual({ kind: "tool", name: "read_file" });
    expect(items()[1]?.toolCalls[1]?.details).toBe('{"exit_code":0}');
    expect(onLeafChanged).toHaveBeenLastCalledWith("t-1");

    reducer.applyEvent(
        at(
            {
                case: "messageSettled",
                value: {
                    message: create(MessageSchema, {
                        id: "t-2",
                        parentId: "t-1",
                        role: MessageRole.TOOL,
                        blocks: [
                            { kind: { case: "text", value: { text: "file" } } },
                        ],
                        toolResult: {
                            toolCallId: "c1",
                            toolName: "read_file",
                            isError: false,
                            details: "",
                        },
                    }),
                },
            },
            3000,
        ),
    );
    expect(currentStep()).toBeNull();

    reducer.applyEvent(
        at(
            {
                case: "stepStarted",
                value: { messageId: "a-2", parentId: "t-2" },
            },
            3100,
        ),
    );
    expect(items()[1]?.status).toBe("done");
    expect(items().at(-1)).toMatchObject({ id: "a-2", parentId: "t-2" });

    reducer.applyEvent(
        at(
            {
                case: "blockDelta",
                value: {
                    blockIndex: 0,
                    part: { case: "text", value: { content: "ans" } },
                },
            },
            3500,
        ),
    );
    reducer.applyEvent(
        at(
            {
                case: "blockDelta",
                value: {
                    blockIndex: 0,
                    part: { case: "text", value: { content: "wer" } },
                },
            },
            3600,
        ),
    );
    expect(items().at(-1)?.content).toBe("answer");

    reducer.applyEvent(at({ case: "turnDone", value: {} }, 4000));
    expect(items().at(-1)).toMatchObject({ status: "done" });

    reducer.applyEvent(
        at(
            {
                case: "turnStarted",
                value: {
                    messageId: "q2",
                    parentId: "a-2",
                    content: "follow me",
                    providerId: "p3",
                    model: "m3",
                },
            },
            4100,
        ),
    );
    expect(onLeafChanged).toHaveBeenLastCalledWith("q2:ai");
    expect(completed()[0]?.map((m) => m.id)).toEqual([
        "user-1",
        "a-1",
        "t-1",
        "t-2",
        "a-2",
    ]);
    expect(items().map((m) => m.id)).toEqual(["q2", "q2:ai"]);

    expect(reducer.applyEvent()).toBe(false);
    expect(reducer.applyEvent(create(SessionEventSchema, {}))).toBe(false);
    expect(
        reducer.applyEvent(at({ case: "blockDelta", value: {} }, 4200)),
    ).toBe(false);
    expect(
        reducer.applyEvent(at({ case: "messageSettled", value: {} }, 4300)),
    ).toBe(true);
});

it("handles messageSettled placeholder binding, duplicate upserts, and steer mid-turn transitions", () => {
    const h0 = harness(true, false);
    h0.reducer.applyEvent(
        at(
            {
                case: "messageSettled",
                value: {
                    message: create(MessageSchema, {
                        id: "u-settled-first",
                        role: MessageRole.USER,
                        blocks: [
                            {
                                kind: {
                                    case: "text",
                                    value: { text: "direct" },
                                },
                            },
                        ],
                    }),
                },
            },
            120,
        ),
    );
    expect(h0.items()[0]?.id).toBe("u-settled-first");
    expect(h0.items()[1]?.parentId).toBe("u-settled-first");

    h0.reducer.applyEvent(
        at(
            {
                case: "messageSettled",
                value: {
                    message: create(MessageSchema, {
                        id: "u-extra",
                        role: MessageRole.USER,
                        blocks: [],
                    }),
                },
            },
            130,
        ),
    );
    expect(h0.items()[0]?.id).toBe("u-extra");

    h0.reducer.applyEvent(
        at(
            {
                case: "messageSettled",
                value: {
                    message: create(MessageSchema, {
                        id: "a-aborted",
                        role: MessageRole.ASSISTANT,
                        status: MessageStatus.ABORTED,
                    }),
                },
            },
            140,
        ),
    );
    expect(h0.items().find((m) => m.id === "a-aborted")?.status).toBe(
        "aborted",
    );

    h0.reducer.applyEvent(
        at(
            {
                case: "messageSettled",
                value: {
                    message: create(MessageSchema, {
                        id: "t-orphan",
                        role: MessageRole.TOOL,
                    }),
                },
            },
            150,
        ),
    );
    h0.reducer.applyEvent(
        at(
            {
                case: "messageSettled",
                value: {
                    message: create(MessageSchema, {
                        id: "t-orphan",
                        role: MessageRole.TOOL,
                    }),
                },
            },
            160,
        ),
    );
    expect(h0.items().filter((m) => m.id === "t-orphan")).toHaveLength(1);

    const h1 = harness(true, false);
    h1.reducer.applyEvent(
        create(SessionEventSchema, {
            kind: {
                case: "turnStarted",
                value: { messageId: "user-root", parentId: "" },
            },
        }),
    );
    expect(h1.items()[0]).toMatchObject({
        id: "user-root",
        parentId: undefined,
        content: "hello",
        createdAtMs: 100,
    });

    h1.reducer.applyEvent(
        at(
            {
                case: "turnStarted",
                value: {
                    messageId: "steer-1",
                    parentId: "user-root",
                    content: "interrupt blank",
                },
            },
            200,
        ),
    );
    expect(h1.completed()[0]?.map((m) => m.id)).toEqual(["user-root"]);
    expect(h1.items().map((m) => m.id)).toEqual(["steer-1", "steer-1:ai"]);

    h1.reducer.applyEvent(
        at(
            {
                case: "stepStarted",
                value: { messageId: "a-steer-1", parentId: "" },
            },
            250,
        ),
    );
    h1.reducer.applyEvent(
        at(
            {
                case: "blockDelta",
                value: {
                    blockIndex: 0,
                    part: { case: "thinking", value: { content: "x" } },
                },
            },
            300,
        ),
    );
    expect(h1.currentStep()).toEqual({ kind: "thinking" });

    h1.reducer.updateCurrent({ content: "keep streaming" });
    expect(h1.currentStep()).toEqual({ kind: "thinking" });

    h1.reducer.applyEvent(
        at(
            {
                case: "turnStarted",
                value: {
                    messageId: "steer-2",
                    parentId: "a-steer-1",
                    content: "interrupt active",
                },
            },
            350,
        ),
    );
    expect(h1.completed()[1]?.find((m) => m.id === "a-steer-1")?.status).toBe(
        "done",
    );

    h1.reducer.updateCurrent({ status: "aborted" });
    expect(h1.currentStep()).toBeNull();
});

it("tracks thinking intervals across interleaved blocks, done, and untimed events", () => {
    const { reducer, items } = harness();
    reducer.applyEvent(
        at(
            {
                case: "blockDelta",
                value: {
                    blockIndex: 0,
                    part: { case: "thinking", value: { content: "first" } },
                },
            },
            1000,
        ),
    );
    reducer.applyEvent(
        at(
            {
                case: "blockDelta",
                value: {
                    blockIndex: 0,
                    part: { case: "thinking", value: { content: " second" } },
                },
            },
            2000,
        ),
    );
    reducer.applyEvent(
        at(
            {
                case: "blockDelta",
                value: {
                    blockIndex: 1,
                    part: {
                        case: "thinking",
                        value: { content: "next block" },
                    },
                },
            },
            2500,
        ),
    );
    reducer.applyEvent(
        at(
            {
                case: "blockDelta",
                value: {
                    blockIndex: 2,
                    part: { case: "text", value: { content: "answer" } },
                },
            },
            3500,
        ),
    );
    reducer.applyEvent(
        at(
            {
                case: "toolCallStarted",
                value: {
                    blockIndex: 3,
                    callId: "call-1",
                    name: "read_file",
                    arguments: "{}",
                },
            },
            4000,
        ),
    );
    reducer.applyEvent(
        at(
            {
                case: "messageSettled",
                value: {
                    message: create(MessageSchema, {
                        id: "tool-1",
                        parentId: "assistant-1",
                        role: MessageRole.TOOL,
                        blocks: [
                            {
                                kind: {
                                    case: "text",
                                    value: { text: "contents" },
                                },
                            },
                        ],
                        toolResult: {
                            toolCallId: "call-1",
                            toolName: "read_file",
                            isError: false,
                        },
                    }),
                },
            },
            6250,
        ),
    );

    expect(items()[0]).toMatchObject({
        thinking: "first second\n\nnext block",
        thinkingStartedAt: 1000,
        thinkingFinishedAt: 3500,
    });
    expect(items()[0]?.blocks[0]).toMatchObject({
        kind: "thinking",
        startedAt: 1000,
        finishedAt: 2500,
    });
    expect(items()[0]?.toolCalls[0]).toMatchObject({
        startedAt: 4000,
        finishedAt: 6250,
        state: "done",
    });

    const untimed = harness();
    untimed.reducer.applyEvent(
        create(SessionEventSchema, {
            kind: {
                case: "blockDelta",
                value: {
                    blockIndex: 0,
                    part: { case: "thinking", value: { content: "untimed" } },
                },
            },
        }),
    );
    untimed.reducer.applyEvent(at({ case: "turnDone", value: {} }, 5000));
    expect(untimed.items()[0]?.thinkingStartedAt).toBeUndefined();
    expect(untimed.items()[0]?.thinkingFinishedAt).toBeUndefined();
});

it("normalizes an empty turnError message", () => {
    const { reducer, items } = harness();
    reducer.applyEvent(at({ case: "turnError", value: { message: "" } }, 2000));

    expect(items()[0]).toMatchObject({ status: "error", error: undefined });
});

it("tracks built-in web searches from start to cited sources", () => {
    const { reducer, items, currentStep } = harness();
    const started = (query: string, ms: number) =>
        reducer.applyEvent(
            at(
                {
                    case: "webSearchStarted",
                    value: { blockIndex: 1, id: "ws1", query },
                },
                ms,
            ),
        );
    reducer.applyEvent(
        at(
            {
                case: "blockDelta",
                value: {
                    blockIndex: 0,
                    part: { case: "thinking", value: { content: "plan" } },
                },
            },
            100,
        ),
    );

    started("", 200);
    expect(currentStep()).toEqual({ kind: "tool", name: "web_search" });
    started("lemma", 250);
    started("", 260);
    reducer.applyEvent(
        at(
            {
                case: "webSearchFinished",
                value: {
                    id: "ws1",
                    query: "",
                    sources: [
                        {
                            title: "Lemma",
                            url: "https://lemma.test",
                            snippet: "agents",
                        },
                    ],
                },
            },
            300,
        ),
    );
    expect(currentStep()).toBeNull();
    reducer.applyEvent(
        at(
            {
                case: "webSearchFinished",
                value: { id: "ws2", query: "late", sources: [] },
            },
            400,
        ),
    );
    reducer.applyEvent(
        at(
            {
                case: "webSearchFinished",
                value: { id: "ws2", query: "later", sources: [] },
            },
            450,
        ),
    );

    expect(items()[0]?.blocks).toEqual([
        { kind: "thinking", thinking: "plan", startedAt: 100, finishedAt: 200 },
        {
            kind: "web_search",
            id: "ws1",
            query: "lemma",
            sources: [
                {
                    title: "Lemma",
                    url: "https://lemma.test",
                    snippet: "agents",
                },
            ],
            state: "done",
            startedAt: 200,
            finishedAt: 300,
        },
        {
            kind: "web_search",
            id: "ws2",
            query: "later",
            sources: [],
            state: "done",
            finishedAt: 450,
        },
    ]);
});

const thinkingDelta: Kind = {
    case: "blockDelta",
    value: {
        blockIndex: 0,
        part: { case: "thinking", value: { content: "hmm" } },
    },
};

const textDelta: Kind = {
    case: "blockDelta",
    value: {
        blockIndex: 1,
        part: { case: "text", value: { content: "answer" } },
    },
};

describe.each<[string, Kind]>([
    ["a text delta", textDelta],
    [
        "a tool call",
        {
            case: "toolCallStarted",
            value: {
                blockIndex: 1,
                callId: "call-1",
                name: "bash",
                arguments: "{}",
            },
        },
    ],
    ["turnDone", { case: "turnDone", value: {} }],
    ["turnAborted", { case: "turnAborted", value: {} }],
    ["turnError", { case: "turnError", value: { message: "failed" } }],
])("thinking interval on %s", (_name, kind) => {
    it("stays unset without thinking", () => {
        const { reducer, items } = harness();
        reducer.applyEvent(at(kind, 2000));

        expect(items()[0]?.thinkingFinishedAt).toBeUndefined();
    });

    it("ends at the first event after thinking", () => {
        const { reducer, items } = harness();
        reducer.applyEvent(at(thinkingDelta, 1000));
        reducer.applyEvent(at(kind, 2000));

        expect(items()[0]?.thinkingFinishedAt).toBe(2000);
    });
});

function harnessWithPriorItem() {
    const state: TurnEventSlice = {
        liveItems: [
            baseMsg("prior-u", "user", { content: "earlier" }),
            baseMsg("user-temp", "user", { content: "hello" }),
            baseMsg("assistant-1", "assistant", { parentId: "user-temp" }),
        ],
        currentStep: null,
        queuedInputs: [],
    };
    const reducer = createTurnEventReducer({
        set: (fn) => {
            state.liveItems = fn(state).liveItems;
        },
        providerId: "provider-1",
        model: "model-1",
        initialId: "assistant-1",
        userPlaceholderId: "user-temp",
        onUserStarted: () => {},
    });
    return { reducer, items: () => state.liveItems };
}

it("preserves unrelated live items when binding a user placeholder via turnStarted or messageSettled", () => {
    const viaStarted = harnessWithPriorItem();
    viaStarted.reducer.applyEvent(
        at(
            {
                case: "turnStarted",
                value: {
                    messageId: "u-real",
                    content: "hello",
                    providerId: "p1",
                    model: "m1",
                },
            },
            1000,
        ),
    );
    expect(viaStarted.items().map((m) => m.id)).toEqual([
        "prior-u",
        "u-real",
        "assistant-1",
    ]);

    const viaSettled = harnessWithPriorItem();
    viaSettled.reducer.applyEvent(
        at(
            {
                case: "messageSettled",
                value: {
                    message: create(MessageSchema, {
                        id: "u-settled",
                        role: MessageRole.USER,
                        status: MessageStatus.DONE,
                    }),
                },
            },
            1000,
        ),
    );
    expect(viaSettled.items().map((m) => m.id)).toEqual([
        "prior-u",
        "u-settled",
        "assistant-1",
    ]);

    const userOnly: TurnEventSlice = {
        liveItems: [baseMsg("u1", "user", { content: "q" })],
        currentStep: null,
        queuedInputs: [],
    };
    const standalone = createTurnEventReducer({
        set: (fn) => {
            userOnly.liveItems = fn(userOnly).liveItems;
        },
        providerId: "p1",
        model: "m1",
        initialId: "missing-ai",
        onUserStarted: () => {},
    });
    standalone.applyEvent(
        at(
            {
                case: "messageSettled",
                value: {
                    message: create(MessageSchema, {
                        id: "a-direct",
                        parentId: "u1",
                        role: MessageRole.ASSISTANT,
                        status: MessageStatus.DONE,
                    }),
                },
            },
            1000,
        ),
    );
    const toolEvent = at(
        {
            case: "messageSettled",
            value: {
                message: create(MessageSchema, {
                    id: "t-dup",
                    parentId: "a-direct",
                    role: MessageRole.TOOL,
                    status: MessageStatus.DONE,
                }),
            },
        },
        1100,
    );
    standalone.applyEvent(toolEvent);
    standalone.applyEvent(toolEvent);
    expect(userOnly.liveItems.map((m) => m.id)).toEqual([
        "u1",
        "a-direct",
        "t-dup",
    ]);

    const preStarted = harness();
    preStarted.reducer.applyEvent(
        at(
            {
                case: "toolCallStarted",
                value: {
                    blockIndex: 0,
                    callId: "c-pre",
                    name: "bash",
                    arguments: "{}",
                },
            },
            1000,
        ),
    );
    preStarted.reducer.applyEvent(
        at(
            {
                case: "messageSettled",
                value: {
                    message: create(MessageSchema, {
                        id: "assistant-1",
                        role: MessageRole.ASSISTANT,
                        status: MessageStatus.DONE,
                        blocks: [
                            {
                                kind: {
                                    case: "toolCall",
                                    value: {
                                        id: "c-pre",
                                        name: "bash",
                                        arguments: "{}",
                                    },
                                },
                            },
                        ],
                    }),
                },
            },
            1100,
        ),
    );
    expect(preStarted.items()[0]?.toolCalls[0]?.id).toBe("c-pre");
});

const textAt = (blockIndex: number, content: string): Kind => ({
    case: "blockDelta",
    value: { blockIndex, part: { case: "text", value: { content } } },
});

const thinkingAt = (blockIndex: number, content: string): Kind => ({
    case: "blockDelta",
    value: { blockIndex, part: { case: "thinking", value: { content } } },
});

const replySummary = (item: UiMessage | undefined) => ({
    content: item?.content,
    thinking: item?.thinking,
    thinkingStartedAt: item?.thinkingStartedAt,
    thinkingFinishedAt: item?.thinkingFinishedAt,
});

const blockSummary = (item: UiMessage | undefined) =>
    deriveBlockSummary(item?.blocks ?? []);

it("keeps each reply summary equal to its blocks across interleaved deltas", () => {
    const { reducer, items } = harness();
    const kinds: Kind[] = [
        thinkingAt(0, "plan"),
        thinkingAt(0, " more"),
        textAt(1, "x"),
        textAt(1, "y"),
        {
            case: "toolCallStarted",
            value: { callId: "c1", name: "bash", arguments: "{}" },
        },
        textAt(3, "z"),
        thinkingAt(4, "again"),
        textAt(1, "w"),
        thinkingAt(0, "!"),
    ];

    for (const [index, kind] of kinds.entries()) {
        reducer.applyEvent(at(kind, 10 * (index + 1)));
        expect(replySummary(items().at(-1))).toEqual(
            blockSummary(items().at(-1)),
        );
    }
    expect(replySummary(items().at(-1))).toEqual({
        content: "xyw\n\nz",
        thinking: "plan more!\n\nagain",
        thinkingStartedAt: 10,
        thinkingFinishedAt: 80,
    });
});
