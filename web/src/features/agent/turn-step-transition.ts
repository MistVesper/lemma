import { InputDelivery } from "@/gen/lemma/v1/agent_pb";
import type {
    QueuedInput,
    StepStarted,
    ToolCallFinished,
    TurnStarted,
} from "@/gen/lemma/v1/agent_pb";

import { isBlankReply, settleStreamingMessage } from "./ui-message";
import type { UiMessage } from "./ui-message";

/** Queued steer or follow-up message waiting on the active session run. */
export interface UiQueuedInput {
    messageId: string;
    content: string;
    providerId: string;
    model: string;
    delivery: "steer" | "follow_up";
}

/** Maps a proto QueuedInput item to its UI queue entry. */
export function toUiQueuedInput(item: QueuedInput): UiQueuedInput {
    return {
        messageId: item.messageId,
        content: item.content,
        providerId: item.providerId,
        model: item.model,
        delivery: item.delivery === InputDelivery.STEER ? "steer" : "follow_up",
    };
}

/** Applies a `TurnStarted` event when an optimistic user placeholder exists. */
export function bindPlaceholderTurn(
    items: UiMessage[],
    placeholderId: string,
    value: TurnStarted,
    providerId: string,
    model: string,
    at: number | undefined,
): UiMessage[] {
    const parentId = normalizeId(value.parentId);
    return items.map((it) => {
        if (it.id === placeholderId) {
            const text = value.content === "" ? it.content : value.content;
            return {
                ...it,
                id: value.messageId,
                parentId,
                blocks: [{ kind: "text", text }],
                content: text,
                createdAtMs: at ?? it.createdAtMs,
            };
        }
        if (it.parentId === placeholderId) {
            return { ...it, parentId: value.messageId, providerId, model };
        }
        return it;
    });
}

/**
 * Appends a newly started user turn and streaming assistant placeholder onto
 * `items`.
 */
export function appendStartedTurn(
    items: UiMessage[],
    prevAssistantId: string,
    aiTempId: string,
    value: TurnStarted,
    providerId: string,
    model: string,
    at: number | undefined,
): UiMessage[] {
    const parentId = normalizeId(value.parentId);
    const settled = items.flatMap((it) => {
        if (it.id !== prevAssistantId || it.status !== "streaming") {
            return [it];
        }
        return isBlankReply(it) ? [] : [settleStreamingMessage(it, "done", at)];
    });
    const withoutDup = settled.filter((it) => it.id !== value.messageId);
    const userMsg: UiMessage = {
        id: value.messageId,
        parentId,
        role: "user",
        blocks: [{ kind: "text", text: value.content }],
        content: value.content,
        thinking: "",
        status: "done",
        providerId: "",
        model: "",
        toolCalls: [],
        createdAtMs: at,
    };
    return [
        ...withoutDup,
        userMsg,
        makeStreamingAssistant(
            aiTempId,
            value.messageId,
            providerId,
            model,
            at,
        ),
    ];
}

/**
 * Binds an existing blank assistant placeholder or appends a new streaming
 * assistant step.
 */
export function applyStartedStep(
    items: UiMessage[],
    currentId: string,
    value: StepStarted,
    providerId: string,
    model: string,
    at: number | undefined,
): UiMessage[] {
    const parentId = normalizeId(value.parentId);
    const current = items.find((it) => it.id === currentId);
    if (
        current !== undefined &&
        current.role === "assistant" &&
        isBlankReply(current)
    ) {
        return items.map((it) =>
            it.id === currentId
                ? { ...it, id: value.messageId, parentId, providerId, model }
                : it,
        );
    }
    return [
        ...items,
        makeStreamingAssistant(
            value.messageId,
            parentId,
            providerId,
            model,
            at,
        ),
    ];
}

/** Appends incremental stdout/stderr delta text to a running tool call. */
export function appendToolOutputDelta(
    item: UiMessage,
    callId: string,
    outputDelta: string,
): UiMessage {
    return {
        ...item,
        toolCalls: item.toolCalls.map((tc) =>
            tc.id === callId ? { ...tc, output: tc.output + outputDelta } : tc,
        ),
    };
}

/**
 * Marks a running tool call settled with its model output, structured
 * `details`, error flag, and finish instant.
 */
export function settleToolCall(
    item: UiMessage,
    finished: ToolCallFinished,
    at: number | undefined,
): UiMessage {
    return {
        ...item,
        toolCalls: item.toolCalls.map((tc) =>
            tc.id === finished.callId
                ? {
                      ...tc,
                      output: finished.content,
                      details: finished.details,
                      isError: finished.isError,
                      state: "done",
                      finishedAt: at,
                  }
                : tc,
        ),
    };
}

/**
 * Resolves the next active tool `LiveStep` from any remaining running tool call
 * on `item`.
 */
export function nextRunningToolStep(
    item: UiMessage,
): { kind: "tool"; name: string } | null {
    const running = item.toolCalls.find((tc) => tc.state === "running");
    return running === undefined ? null : { kind: "tool", name: running.name };
}

/** Normalizes empty or absent protocol identifier strings to undefined. */
export function normalizeId(value: string | undefined): string | undefined {
    return value === undefined || value === "" ? undefined : value;
}

function makeStreamingAssistant(
    id: string,
    parentId: string | undefined,
    providerId: string,
    model: string,
    createdAtMs: number | undefined,
): UiMessage {
    return {
        id,
        parentId,
        role: "assistant",
        blocks: [],
        content: "",
        thinking: "",
        status: "streaming",
        providerId,
        model,
        toolCalls: [],
        createdAtMs,
    };
}
