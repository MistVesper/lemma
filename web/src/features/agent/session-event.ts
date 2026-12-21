import type { Timestamp } from "@bufbuild/protobuf/wkt";

import type {
    SessionEvent,
    StepStarted,
    ToolCallStarted,
    ToolCallUpdated,
    TurnStarted,
} from "@/gen/lemma/v1/agent_pb";
import { MessageRole } from "@/gen/lemma/v1/session_pb";
import type { Message } from "@/gen/lemma/v1/session_pb";

import { closeTurn, NO_SEARCHES } from "./live-state";
import type { WatchState } from "./live-state";
import {
    assistantStep,
    runningToolResult,
    userMessage,
    withBlockDelta,
    withToolOutput,
    withWebSearch,
} from "./partial-message";

/**
 * `state` after `event`. Events build partial messages only for what the engine
 * has not settled, so replaying a run over a snapshot that already holds its
 * settled messages leaves them in place.
 */
export function applySessionEvent(
    state: WatchState,
    event: SessionEvent,
): WatchState {
    const at = event.occurredAt;
    const { kind } = event;
    switch (kind.case) {
        case "turnStarted":
            return startTurn(state, kind.value, at);
        case "stepStarted":
            return startStep(state, kind.value, at);
        case "blockDelta":
            return updateStep(
                state,
                (step) => withBlockDelta(step, kind.value, at),
                state.live.searching,
            );
        case "webSearchStarted":
            return updateStep(
                state,
                (step) => withWebSearch(step, kind.value, at),
                new Set(state.live.searching).add(kind.value.id),
            );
        case "webSearchFinished": {
            const searching = new Set(state.live.searching);
            searching.delete(kind.value.id);
            return updateStep(
                state,
                (step) => withWebSearch(step, kind.value, at),
                searching,
            );
        }
        case "toolCallStarted":
            return startToolCall(state, kind.value, at);
        case "toolCallUpdated":
            return appendToolOutput(state, kind.value);
        case "messageSettled":
            return kind.value.message === undefined
                ? state
                : settleMessage(state, kind.value.message);
        case "queueUpdated":
            return {
                ...state,
                live: { ...state.live, queued: kind.value.items },
            };
        case "turnDone":
            return closeTurn(state, "done", undefined, at);
        case "turnAborted":
            return closeTurn(state, "aborted", undefined, at);
        case "turnError":
            return closeTurn(state, "error", kind.value.failure, at);
        default:
            return state;
    }
}

function startTurn(
    state: WatchState,
    turn: TurnStarted,
    at: Timestamp | undefined,
): WatchState {
    const known =
        state.messages.some((m) => m.id === turn.messageId) ||
        state.live.unsettled.some((m) => m.id === turn.messageId);
    const unsettled = known
        ? state.live.unsettled
        : [
              ...state.live.unsettled,
              userMessage(turn.messageId, turn.parentId, turn.content, at),
          ];
    return {
        messages: state.messages,
        leafId: turn.messageId,
        live: { ...state.live, unsettled, turnOpen: true },
    };
}

function startStep(
    state: WatchState,
    step: StepStarted,
    at: Timestamp | undefined,
): WatchState {
    if (state.messages.some((m) => m.id === step.messageId)) {
        return { ...state, leafId: step.messageId };
    }
    return {
        messages: state.messages,
        leafId: step.messageId,
        live: {
            ...state.live,
            unsettled: [...state.live.unsettled, assistantStep(step, at)],
        },
    };
}

function updateStep(
    state: WatchState,
    update: (step: Message) => Message,
    searching: ReadonlySet<string>,
): WatchState {
    const index = state.live.unsettled.findLastIndex(
        (m) => m.role === MessageRole.ASSISTANT,
    );
    const step = state.live.unsettled[index];
    if (step === undefined) {
        return state;
    }
    return {
        ...state,
        live: {
            ...state.live,
            unsettled: state.live.unsettled.with(index, update(step)),
            searching,
        },
    };
}

function startToolCall(
    state: WatchState,
    call: ToolCallStarted,
    at: Timestamp | undefined,
): WatchState {
    const settled = state.messages.some(
        (m) =>
            m.parentId === state.leafId &&
            m.toolResult?.toolCallId === call.callId,
    );
    if (settled) {
        return state;
    }
    const result = runningToolResult(call, state.leafId, at);
    return {
        messages: state.messages,
        leafId: result.id,
        live: { ...state.live, unsettled: [...state.live.unsettled, result] },
    };
}

function appendToolOutput(
    state: WatchState,
    update: ToolCallUpdated,
): WatchState {
    const index = state.live.unsettled.findIndex(
        (m) => m.toolResult?.toolCallId === update.callId,
    );
    const result = state.live.unsettled[index];
    if (result === undefined) {
        return state;
    }
    return {
        ...state,
        live: {
            ...state.live,
            unsettled: state.live.unsettled.with(
                index,
                withToolOutput(result, update.outputDelta),
            ),
        },
    };
}

function settleMessage(state: WatchState, message: Message): WatchState {
    const callId = message.toolResult?.toolCallId;
    const unsettled = state.live.unsettled.filter(
        (m) =>
            m.id !== message.id &&
            (callId === undefined || m.toolResult?.toolCallId !== callId),
    );
    const known = state.messages.some((m) => m.id === message.id);
    return {
        messages: known ? state.messages : [...state.messages, message],
        leafId: message.id,
        live: {
            ...state.live,
            unsettled,
            searching:
                message.role === MessageRole.ASSISTANT
                    ? NO_SEARCHES
                    : state.live.searching,
        },
    };
}
