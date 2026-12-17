import { create } from "@bufbuild/protobuf";
import type { MessageInitShape } from "@bufbuild/protobuf";
import { timestampFromMs } from "@bufbuild/protobuf/wkt";
import { describe, expect, it } from "vitest";

import {
    InputDelivery,
    QueuedInputSchema,
    SessionEventSchema,
} from "@/gen/lemma/v1/agent_pb";
import type { SessionEvent } from "@/gen/lemma/v1/agent_pb";
import {
    MessageRole,
    MessageSchema,
    MessageStatus,
} from "@/gen/lemma/v1/session_pb";
import type { Message } from "@/gen/lemma/v1/session_pb";

import { openLive } from "./live-state";
import type { WatchState } from "./live-state";
import { messageText } from "./message-text";
import { userMessage } from "./partial-message";
import { applySessionEvent } from "./session-event";

type EventKind = NonNullable<
    MessageInitShape<typeof SessionEventSchema>["kind"]
>;

type MessageInit = MessageInitShape<typeof MessageSchema>;

const event = (kind: EventKind, atMs = 1000): SessionEvent =>
    create(SessionEventSchema, { occurredAt: timestampFromMs(atMs), kind });

const settled = (init: MessageInit): Message =>
    create(MessageSchema, { status: MessageStatus.DONE, ...init });

const text = (value: string) =>
    ({ kind: { case: "text", value: { text: value } } }) as const;

const applyAll = (state: WatchState, events: SessionEvent[]): WatchState =>
    events.reduce(applySessionEvent, state);

const partialText = (state: WatchState): string | undefined => {
    const partial = state.live.unsettled[0];
    return partial === undefined ? undefined : messageText(partial);
};

const u1 = settled({ id: "u1", role: MessageRole.USER, blocks: [text("hi")] });
const a1 = settled({
    id: "a1",
    parentId: "u1",
    role: MessageRole.ASSISTANT,
    providerId: "p1",
    model: "m1",
    blocks: [
        text("Checking."),
        { kind: { case: "toolCall", value: { id: "c1", name: "bash" } } },
    ],
});
const r1 = settled({
    id: "r1",
    parentId: "a1",
    role: MessageRole.TOOL,
    blocks: [text("ok")],
    toolResult: { toolCallId: "c1", toolName: "bash" },
});
const a2 = settled({
    id: "a2",
    parentId: "r1",
    role: MessageRole.ASSISTANT,
    blocks: [text("Done.")],
});

/** The events of a run that sends `u1`, runs tool call `c1`, and answers. */
const runEvents = (): SessionEvent[] => [
    event({
        case: "turnStarted",
        value: {
            messageId: "u1",
            content: "hi",
            providerId: "p1",
            model: "m1",
        },
    }),
    event({ case: "messageSettled", value: { message: u1 } }),
    event({
        case: "stepStarted",
        value: {
            messageId: "a1",
            parentId: "u1",
            providerId: "p1",
            model: "m1",
        },
    }),
    event({
        case: "blockDelta",
        value: {
            blockIndex: 0,
            part: { case: "text", value: { content: "Checking." } },
        },
    }),
    event({ case: "messageSettled", value: { message: a1 } }),
    event({
        case: "toolCallStarted",
        value: { blockIndex: 1, callId: "c1", name: "bash", arguments: "{}" },
    }),
    event({
        case: "toolCallUpdated",
        value: { callId: "c1", outputDelta: "ok" },
    }),
    event({ case: "messageSettled", value: { message: r1 } }),
    event({
        case: "stepStarted",
        value: {
            messageId: "a2",
            parentId: "r1",
            providerId: "p1",
            model: "m1",
        },
    }),
    event({
        case: "blockDelta",
        value: {
            blockIndex: 0,
            part: { case: "text", value: { content: "Done." } },
        },
    }),
    event({ case: "messageSettled", value: { message: a2 } }),
    event({ case: "turnDone", value: {} }),
];

const watching = (
    messages: readonly Message[],
    leafId: string | undefined,
): WatchState => ({ messages, leafId, live: openLive([]) });

describe("applySessionEvent", () => {
    it("streams a sent turn into partial messages that settled records replace", () => {
        const sent: WatchState = {
            messages: [],
            leafId: "u1",
            live: openLive([
                userMessage("u1", undefined, "hi", timestampFromMs(1)),
            ]),
        };
        const events = runEvents();

        const started = applyAll(sent, events.slice(0, 1));
        const streaming = applyAll(started, events.slice(1, 4));
        const running = applyAll(streaming, events.slice(4, 7));
        const done = applyAll(running, events.slice(7));

        expect(started.live.unsettled.map((m) => m.id)).toEqual(["u1"]);
        expect(started.leafId).toBe("u1");
        expect(streaming.messages).toEqual([u1]);
        expect(streaming.leafId).toBe("a1");
        expect(streaming.live.unsettled[0]).toMatchObject({
            id: "a1",
            parentId: "u1",
            role: MessageRole.ASSISTANT,
            status: MessageStatus.UNSPECIFIED,
            providerId: "p1",
            model: "m1",
        });
        expect(partialText(streaming)).toBe("Checking.");
        expect(running.messages).toEqual([u1, a1]);
        expect(running.leafId).toBe("tool-call:c1");
        expect(running.live.unsettled[0]).toMatchObject({
            id: "tool-call:c1",
            parentId: "a1",
            role: MessageRole.TOOL,
            toolResult: { toolCallId: "c1", toolName: "bash" },
        });
        expect(partialText(running)).toBe("ok");
        const extended = applySessionEvent(
            running,
            event({
                case: "toolCallUpdated",
                value: { callId: "c1", outputDelta: " more" },
            }),
        );
        expect(partialText(extended)).toBe("ok more");
        expect(done.messages).toEqual([u1, a1, r1, a2]);
        expect(done.leafId).toBe("a2");
        expect(done.live).toMatchObject({ unsettled: [], turnOpen: false });
    });

    it("leaves the settled messages of a snapshot in place when it replays their run", () => {
        const fromEmpty = applyAll(watching([], undefined), runEvents());
        const snapshot = [u1, a1, r1, a2];
        const fromSnapshot = applyAll(watching(snapshot, "a2"), runEvents());
        const midStep = applyAll(
            watching([u1, a1, r1], "r1"),
            runEvents().slice(0, -2),
        );

        expect(fromEmpty.messages).toEqual(snapshot);
        expect(fromSnapshot.messages).toBe(snapshot);
        expect(fromSnapshot.leafId).toBe("a2");
        expect(fromSnapshot.live.unsettled).toEqual([]);
        expect(midStep.messages).toEqual([u1, a1, r1]);
        expect(midStep.live.unsettled.map((m) => m.id)).toEqual(["a2"]);
        expect(partialText(midStep)).toBe("Done.");
    });

    it("appends text and thinking deltas to their blocks and closes thinking when other content starts", () => {
        const opened = applySessionEvent(
            watching([u1], "u1"),
            event({
                case: "stepStarted",
                value: {
                    messageId: "a1",
                    parentId: "u1",
                    providerId: "p1",
                    model: "m1",
                },
            }),
        );
        const delta = (
            blockIndex: number,
            part: "text" | "thinking",
            content: string,
            atMs: number,
        ) =>
            event(
                {
                    case: "blockDelta",
                    value: {
                        blockIndex,
                        part: { case: part, value: { content } },
                    },
                },
                atMs,
            );

        const state = applyAll(opened, [
            delta(0, "thinking", "Plan", 1000),
            delta(0, "thinking", " more", 1100),
            delta(1, "thinking", "Second", 1200),
            delta(2, "text", "Hello", 1300),
            delta(2, "text", " world", 1400),
            delta(3, "thinking", "Again", 1500),
        ]);

        expect(state.live.unsettled[0]?.blocks).toMatchObject([
            {
                kind: {
                    case: "thinking",
                    value: {
                        thinking: "Plan more",
                        startedAt: timestampFromMs(1000),
                        finishedAt: timestampFromMs(1200),
                    },
                },
            },
            {
                kind: {
                    case: "thinking",
                    value: {
                        thinking: "Second",
                        startedAt: timestampFromMs(1200),
                        finishedAt: timestampFromMs(1300),
                    },
                },
            },
            { kind: { case: "text", value: { text: "Hello world" } } },
            {
                kind: {
                    case: "thinking",
                    value: {
                        thinking: "Again",
                        startedAt: timestampFromMs(1500),
                    },
                },
            },
        ]);
        expect(
            state.live.unsettled[0]?.blocks[3]?.kind.value,
        ).not.toHaveProperty("finishedAt");
    });

    it("tracks built-in web searches from start to cited sources", () => {
        const opened = applySessionEvent(
            watching([u1], "u1"),
            event({
                case: "stepStarted",
                value: {
                    messageId: "a1",
                    parentId: "u1",
                    providerId: "p1",
                    model: "m1",
                },
            }),
        );
        const source = {
            title: "Lemma",
            url: "https://lemma.test",
            snippet: "",
        };

        const started = applyAll(opened, [
            event({
                case: "webSearchStarted",
                value: { blockIndex: 0, id: "ws1", query: "" },
            }),
            event({
                case: "webSearchStarted",
                value: { blockIndex: 0, id: "ws1", query: "lemma" },
            }),
            event({
                case: "webSearchStarted",
                value: { blockIndex: 0, id: "ws1", query: "" },
            }),
        ]);
        const finished = applyAll(started, [
            event({
                case: "webSearchFinished",
                value: { id: "ws1", query: "", sources: [source] },
            }),
            event({
                case: "webSearchFinished",
                value: { id: "ws2", query: "rust", sources: [] },
            }),
        ]);

        expect([...started.live.searching]).toEqual(["ws1"]);
        expect(started.live.unsettled[0]?.blocks).toMatchObject([
            {
                kind: {
                    case: "webSearch",
                    value: { id: "ws1", query: "lemma", sources: [] },
                },
            },
        ]);
        expect([...finished.live.searching]).toEqual([]);
        expect(finished.live.unsettled[0]?.blocks).toMatchObject([
            {
                kind: {
                    case: "webSearch",
                    value: { id: "ws1", query: "lemma", sources: [source] },
                },
            },
            {
                kind: {
                    case: "webSearch",
                    value: { id: "ws2", query: "rust", sources: [] },
                },
            },
        ]);
    });

    it("reopens the turn for a steered or queued turn and records the queue", () => {
        const queued = create(QueuedInputSchema, {
            messageId: "u3",
            content: "later",
            delivery: InputDelivery.FOLLOW_UP,
        });
        const closed = applyAll(watching([u1, a1, r1, a2], "a2"), [
            event({ case: "queueUpdated", value: { items: [queued] } }),
            event({ case: "turnDone", value: {} }),
        ]);
        const followUp = applySessionEvent(
            closed,
            event({
                case: "turnStarted",
                value: { messageId: "u3", parentId: "a2", content: "later" },
            }),
        );

        expect(closed.live).toMatchObject({
            queued: [queued],
            turnOpen: false,
        });
        expect(followUp.leafId).toBe("u3");
        expect(followUp.live.turnOpen).toBe(true);
        expect(followUp.live.unsettled[0]).toMatchObject({
            id: "u3",
            parentId: "a2",
            role: MessageRole.USER,
        });
        expect(partialText(followUp)).toBe("later");
    });

    it("ignores content events that match no partial message", () => {
        const state = watching([u1], "u1");
        const ignored: EventKind[] = [
            {
                case: "blockDelta",
                value: {
                    blockIndex: 0,
                    part: { case: "text", value: { content: "x" } },
                },
            },
            {
                case: "toolCallUpdated",
                value: { callId: "c9", outputDelta: "x" },
            },
            { case: "messageSettled", value: {} },
            { case: undefined },
        ];

        for (const kind of ignored) {
            expect(applySessionEvent(state, event(kind))).toBe(state);
        }
        const opened = applySessionEvent(
            state,
            event({
                case: "stepStarted",
                value: {
                    messageId: "a1",
                    parentId: "u1",
                    providerId: "p1",
                    model: "m1",
                },
            }),
        );
        const partless = applySessionEvent(
            opened,
            event({ case: "blockDelta", value: { blockIndex: 0 } }),
        );
        expect(partless.live.unsettled[0]).toBe(opened.live.unsettled[0]);
    });
});
