import { InputDelivery } from "@/gen/lemma/v1/agent_pb";
import type {
    QueuedInput,
    StepStarted,
    TurnStarted,
} from "@/gen/lemma/v1/agent_pb";

import { isBlankReply, settleStreamingMessage } from "./ui-message";
import type { UiMessage } from "./ui-message";

export { applySettledMessage } from "./settled-message";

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
 * Settles any trailing streaming assistant message on `items` before starting a
 * follow-up or steer turn.
 */
export function finalizePriorTurnItems(
    items: UiMessage[],
    prevAssistantId: string,
    at: number | undefined,
): UiMessage[] {
    return items.flatMap((it) => {
        if (it.id !== prevAssistantId || it.status !== "streaming") {
            return [it];
        }
        return isBlankReply(it) ? [] : [settleStreamingMessage(it, "done", at)];
    });
}

/** Builds the `[user, streamingAssistant]` pair for a newly started turn. */
export function buildStartedTurnPair(
    aiTempId: string,
    value: TurnStarted,
    providerId: string,
    model: string,
    at: number | undefined,
): UiMessage[] {
    const parentId = normalizeId(value.parentId);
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
 * Binds an existing blank assistant placeholder or settles the prior step and
 * appends a new streaming assistant step.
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
    const settledPrior = items.map((it) =>
        it.id === currentId && it.status === "streaming"
            ? settleStreamingMessage(it, "done", at)
            : it,
    );
    return [
        ...settledPrior,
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
 * Resolves the next active tool `LiveStep` from any remaining running tool call
 * on `item`.
 */
export function nextRunningToolStep(
    item: UiMessage | undefined,
): { kind: "tool"; name: string } | null {
    const running = item?.toolCalls.find((tc) => tc.state === "running");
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
