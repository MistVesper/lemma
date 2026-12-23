import { describe, expect, it } from "vitest";

import type { Message } from "@/gen/wire/Message";
import type { QueuedInput } from "@/gen/wire/QueuedInput";
import type { SessionEvent } from "@/gen/wire/SessionEvent";
import type { SessionEventKind } from "@/gen/wire/SessionEventKind";
import { wireEvent, wireMessage } from "@/testing/wire";

import { openLive } from "./live-state";
import type { WatchState } from "./live-state";
import { messageText } from "./message-text";
import { userMessage } from "./partial-message";
import { applySessionEvent } from "./session-event";

const event = (kind: SessionEventKind, atMs = 1000): SessionEvent =>
    wireEvent(1, kind, atMs);

const settled = wireMessage;

const text = (value: string) => ({ case: "text", value }) as const;

const applyAll = (state: WatchState, events: SessionEvent[]): WatchState =>
    events.reduce(applySessionEvent, state);

const partialText = (state: WatchState): string | undefined => {
    const partial = state.live.unsettled[0];
    return partial === undefined ? undefined : messageText(partial);
};

const u1 = settled({ id: "u1", role: "user", blocks: [text("hi")] });
const a1 = settled({
    id: "a1",
    parentId: "u1",
    role: "assistant",
    providerId: "p1",
    model: "m1",
    blocks: [
        text("Checking."),
        {
            case: "toolCall",
            value: { id: "c1", name: "bash", arguments: "{}" },
        },
    ],
});
const r1 = settled({
    id: "r1",
    parentId: "a1",
    role: "tool",
    blocks: [text("ok")],
    toolResult: { toolCallId: "c1", toolName: "bash", isError: false },
});
const a2 = settled({
    id: "a2",
    parentId: "r1",
    role: "assistant",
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
    event({ case: "messageSettled", value: u1 }),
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
        case: "textDelta",
        value: { blockIndex: 0, content: "Checking." },
    }),
    event({ case: "messageSettled", value: a1 }),
    event({
        case: "toolCallStarted",
        value: { blockIndex: 1, callId: "c1", name: "bash", arguments: "{}" },
    }),
    event({
        case: "toolCallUpdated",
        value: { callId: "c1", outputDelta: "ok" },
    }),
    event({ case: "messageSettled", value: r1 }),
    event({
        case: "stepStarted",
        value: {
            messageId: "a2",
            parentId: "r1",
            providerId: "p1",
            model: "m1",
        },
    }),
    event({ case: "textDelta", value: { blockIndex: 0, content: "Done." } }),
    event({ case: "messageSettled", value: a2 }),
    event({ case: "turnDone" }),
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
            live: openLive([userMessage("u1", undefined, "hi", 1)]),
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
            role: "assistant",
            status: "unspecified",
            providerId: "p1",
            model: "m1",
        });
        expect(partialText(streaming)).toBe("Checking.");
        expect(running.messages).toEqual([u1, a1]);
        expect(running.leafId).toBe("tool-call:c1");
        expect(running.live.unsettled[0]).toMatchObject({
            id: "tool-call:c1",
            parentId: "a1",
            role: "tool",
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
            part: "textDelta" | "thinkingDelta",
            content: string,
            atMs: number,
        ) => event({ case: part, value: { blockIndex, content } }, atMs);

        const state = applyAll(opened, [
            delta(0, "thinkingDelta", "Plan", 1000),
            delta(0, "thinkingDelta", " more", 1100),
            delta(1, "thinkingDelta", "Second", 1200),
            delta(2, "textDelta", "Hello", 1300),
            delta(2, "textDelta", " world", 1400),
            delta(3, "thinkingDelta", "Again", 1500),
        ]);

        expect(state.live.unsettled[0]?.blocks).toMatchObject([
            {
                case: "thinking",
                value: {
                    thinking: "Plan more",
                    startedAt: 1000,
                    finishedAt: 1200,
                },
            },
            {
                case: "thinking",
                value: {
                    thinking: "Second",
                    startedAt: 1200,
                    finishedAt: 1300,
                },
            },
            { case: "text", value: "Hello world" },
            { case: "thinking", value: { thinking: "Again", startedAt: 1500 } },
        ]);
        expect(state.live.unsettled[0]?.blocks[3]?.value).not.toHaveProperty(
            "finishedAt",
        );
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
                case: "webSearch",
                value: { id: "ws1", query: "lemma", sources: [] },
            },
        ]);
        expect([...finished.live.searching]).toEqual([]);
        expect(finished.live.unsettled[0]?.blocks).toMatchObject([
            {
                case: "webSearch",
                value: { id: "ws1", query: "lemma", sources: [source] },
            },
            {
                case: "webSearch",
                value: { id: "ws2", query: "rust", sources: [] },
            },
        ]);
    });

    it("reopens the turn for a steered or queued turn and records the queue", () => {
        const queued: QueuedInput = {
            messageId: "u3",
            content: "later",
            providerId: "p1",
            model: "m1",
            delivery: "followUp",
        };
        const closed = applyAll(watching([u1, a1, r1, a2], "a2"), [
            event({ case: "queueUpdated", value: [queued] }),
            event({ case: "turnDone" }),
        ]);
        const followUp = applySessionEvent(
            closed,
            event({
                case: "turnStarted",
                value: {
                    messageId: "u3",
                    parentId: "a2",
                    content: "later",
                    providerId: "p1",
                    model: "m1",
                },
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
            role: "user",
        });
        expect(partialText(followUp)).toBe("later");
    });

    it("ignores content events that match no partial message", () => {
        const state = watching([u1], "u1");
        const ignored: SessionEventKind[] = [
            { case: "textDelta", value: { blockIndex: 0, content: "x" } },
            {
                case: "toolCallUpdated",
                value: { callId: "c9", outputDelta: "x" },
            },
        ];

        for (const kind of ignored) {
            expect(applySessionEvent(state, event(kind))).toBe(state);
        }
    });
});
