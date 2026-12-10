import { create } from "@bufbuild/protobuf";
import type { MessageInitShape } from "@bufbuild/protobuf";
import { timestampFromDate } from "@bufbuild/protobuf/wkt";
import { describe, expect, it, vi } from "vitest";

import { InputDelivery, SessionEventSchema } from "@/gen/lemma/v1/agent_pb";
import type { SessionEvent } from "@/gen/lemma/v1/agent_pb";

import { createTurnEventReducer } from "./turn-event-reducer";
import type {
    LiveStep,
    TurnEventSet,
    TurnEventSlice,
} from "./turn-event-reducer";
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

function harness(withUser = false, withStepCallback = withUser) {
    const state: TurnEventSlice = {
        items: [
            ...(withUser
                ? [
                      baseMsg("prev-0", "user", { content: "prior" }),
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
        reconnectingOffset: null,
        queuedInputs: [],
    };
    const onUserStarted =
        vi.fn<(messageId: string, parentId?: string) => void>();
    const onStepStarted = vi.fn<(messageId: string) => void>();
    const set: TurnEventSet = (fn) => {
        const patch = fn(state);
        state.items = patch.items;
        if (patch.currentStep !== undefined) {
            state.currentStep = patch.currentStep;
        }
        if (patch.reconnectingOffset !== undefined) {
            state.reconnectingOffset = patch.reconnectingOffset;
        }
        if (patch.queuedInputs !== undefined) {
            state.queuedInputs = patch.queuedInputs;
        }
    };
    const reducer = createTurnEventReducer({
        set,
        providerId: "provider-1",
        model: "model-1",
        initialId: "assistant-1",
        userPlaceholderId: withUser ? "user-temp" : undefined,
        onUserStarted,
        onStepStarted: withStepCallback ? onStepStarted : undefined,
    });
    return {
        reducer,
        items: () => state.items,
        currentStep: (): LiveStep => state.currentStep,
        queuedInputs: () => state.queuedInputs,
        onUserStarted,
        onStepStarted,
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

it("binds placeholders, streams interleaved blocks, live tool output, queue updates, and follow-up turns", () => {
    const {
        reducer,
        items,
        currentStep,
        queuedInputs,
        onUserStarted,
        onStepStarted,
    } = harness(true);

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
    );
    expect(onUserStarted).toHaveBeenCalledWith("user-1", "prev-0");
    expect(items()[1]).toMatchObject({
        id: "user-1",
        parentId: "prev-0",
        content: "hello updated",
        createdAtMs: 500,
    });
    expect(items()[2]).toMatchObject({
        id: "assistant-1",
        parentId: "user-1",
        providerId: "p2",
        model: "m2",
    });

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
    expect(onStepStarted).toHaveBeenCalledWith("a-1");
    expect(items()[2]).toMatchObject({ id: "a-1", parentId: "user-1" });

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
    );
    expect(currentStep()).toEqual({ kind: "thinking" });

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
    expect(currentStep()).toEqual({ kind: "tool", name: "bash" });

    reducer.applyEvent(
        at(
            {
                case: "toolCallUpdated",
                value: { callId: "c2", outputDelta: "chunk 1\n" },
            },
            2200,
        ),
    );
    reducer.applyEvent(
        at(
            {
                case: "toolCallUpdated",
                value: { callId: "c2", outputDelta: "chunk 2" },
            },
            2300,
        ),
    );
    expect(items()[2]?.toolCalls[1]?.output).toBe("chunk 1\nchunk 2");
    expect(items()[2]?.toolCalls[0]?.output).toBe("");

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
                case: "toolCallFinished",
                value: {
                    callId: "c2",
                    content: "chunk 1\nchunk 2",
                    isError: false,
                    details: '{"exit_code":0}',
                },
            },
            2500,
        ),
    );
    expect(currentStep()).toEqual({ kind: "tool", name: "read_file" });
    expect(items()[2]?.toolCalls[1]?.details).toBe('{"exit_code":0}');

    reducer.applyEvent(
        at(
            {
                case: "toolCallFinished",
                value: {
                    callId: "c1",
                    content: "file",
                    isError: false,
                    details: "",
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
    expect(items()).toHaveLength(4);
    expect(items()[3]).toMatchObject({ id: "a-2", parentId: "t-2" });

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
    expect(items()[3]?.content).toBe("answer");

    reducer.applyEvent(at({ case: "turnDone", value: {} }, 4000));
    expect(items()[3]).toMatchObject({ status: "done" });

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
    expect(onStepStarted).toHaveBeenLastCalledWith("q2:ai");
    expect(items().map((m) => m.id)).toEqual([
        "prev-0",
        "user-1",
        "a-1",
        "a-2",
        "q2",
        "q2:ai",
    ]);

    reducer.applyEvent();
    reducer.applyEvent(create(SessionEventSchema, {}));
    reducer.applyEvent(at({ case: "blockDelta", value: {} }, 4200));
});

it("handles untimed placeholder turnStarted, steer mid-turn transitions, and updateCurrent", () => {
    const h1 = harness(true, false);
    h1.reducer.applyEvent(
        create(SessionEventSchema, {
            kind: {
                case: "turnStarted",
                value: { messageId: "user-root", parentId: "" },
            },
        }),
    );
    expect(h1.items()[1]).toMatchObject({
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
    expect(h1.items().map((m) => m.id)).toEqual([
        "prev-0",
        "user-root",
        "steer-1",
        "steer-1:ai",
    ]);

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
    expect(h1.items().find((m) => m.id === "a-steer-1")?.status).toBe("done");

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
                case: "toolCallFinished",
                value: {
                    callId: "call-1",
                    content: "contents",
                    isError: false,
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
    reducer.applyEvent(
        at({ case: "blockDelta", value: { blockIndex: 3 } }, 500),
    );
    reducer.applyEvent(create(SessionEventSchema, { seq: 9n }));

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
