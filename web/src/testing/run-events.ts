import type { Message } from "@/gen/wire/Message";
import type { SessionEventKind } from "@/gen/wire/SessionEventKind";
import type { SessionFrame } from "@/gen/wire/SessionFrame";

import { wireEvent, wireFrame, wireMessage } from "./wire";

/** A settled question with `text`. */
export const question = (
    id: string,
    text: string,
    init: Partial<Message> = {},
): Message =>
    wireMessage({
        id,
        role: "user",
        blocks: [{ case: "text", value: text }],
        ...init,
    });

/** A settled reply of `m1` on `p1` with `text`, if any, to `parentId`. */
export const answer = (
    id: string,
    text: string,
    parentId: string,
    init: Partial<Message> = {},
): Message =>
    wireMessage({
        id,
        role: "assistant",
        blocks: text === "" ? [] : [{ case: "text", value: text }],
        parentId,
        endpointId: "p1:openai-chat-completions",
        model: "m1",
        ...init,
    });

/** A batch of `kinds` numbered from `seq`. */
export const eventFrame = (
    seq: number,
    ...kinds: SessionEventKind[]
): SessionFrame =>
    wireFrame(kinds.map((kind, index) => wireEvent(seq + index, kind)));

export const turnStarted = (
    messageId: string,
    content: string,
    parentId?: string,
): SessionEventKind => ({
    case: "turnStarted",
    value: {
        messageId,
        content,
        endpointId: "p1:openai-chat-completions",
        model: "m1",
        ...(parentId === undefined ? {} : { parentId }),
    },
});

export const stepStarted = (
    messageId: string,
    parentId: string,
): SessionEventKind => ({
    case: "stepStarted",
    value: {
        messageId,
        parentId,
        endpointId: "p1:openai-chat-completions",
        model: "m1",
    },
});

export const textDelta = (
    content: string,
    blockIndex = 0,
): SessionEventKind => ({ case: "textDelta", value: { blockIndex, content } });

export const thinkingDelta = (content: string): SessionEventKind => ({
    case: "thinkingDelta",
    value: { blockIndex: 0, content },
});

/** The events that end a turn once its `messages` are stored. */
export const turnDone = (...messages: Message[]): SessionEventKind[] => [
    ...messages.map((value) => ({ case: "messageSettled" as const, value })),
    { case: "turnDone" },
];
