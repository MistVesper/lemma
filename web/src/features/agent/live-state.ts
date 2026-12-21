import type { Timestamp } from "@bufbuild/protobuf/wkt";

import type { QueuedInput } from "@/gen/lemma/v1/agent_pb";
import type { Failure } from "@/gen/lemma/v1/errors_pb";
import { MessageRole, MessageStatus } from "@/gen/lemma/v1/session_pb";
import type { Message } from "@/gen/lemma/v1/session_pb";

import { outcomeMessage, withStatus } from "./partial-message";

/** What the client tracks while it watches a session run. */
export interface LiveState {
    /** The optimistic user message, the streaming step, or running tool results. */
    unsettled: readonly Message[];
    /** Built-in web searches the streaming step started and has not finished. */
    searching: ReadonlySet<string>;
    queued: readonly QueuedInput[];
    reconnecting: boolean;
    /**
     * The current turn has not received its `TurnDone`, `TurnAborted`, or
     * `TurnError`.
     */
    turnOpen: boolean;
}

/**
 * The settled messages, the active leaf, and the live run that a session watch
 * updates; `messages` never holds an ID of `live.unsettled`.
 */
export interface WatchState {
    messages: readonly Message[];
    leafId: string | undefined;
    live: LiveState;
}

export type TurnOutcomeKind = "done" | "aborted" | "error";

/** The searches of a step that runs none. */
export const NO_SEARCHES: ReadonlySet<string> = new Set();

const OUTCOME_STATUS = {
    done: MessageStatus.DONE,
    aborted: MessageStatus.ABORTED,
    error: MessageStatus.ERROR,
} as const;

/** The live state of a run whose turn is open with `unsettled` messages. */
export function openLive(unsettled: readonly Message[]): LiveState {
    return {
        unsettled,
        searching: NO_SEARCHES,
        queued: [],
        reconnecting: false,
        turnOpen: true,
    };
}

/**
 * Ends the open turn with `outcome`. Its partial messages settle locally; an
 * aborted or failed turn marks its leaf assistant step, or adds an outcome
 * message after a leaf user message or tool result. Messages the outcome leaves
 * unchanged keep their identity.
 */
export function closeTurn(
    state: WatchState,
    outcome: TurnOutcomeKind,
    failure: Failure | undefined,
    at: Timestamp | undefined,
): WatchState {
    if (!state.live.turnOpen) {
        return state;
    }
    const status = OUTCOME_STATUS[outcome];
    const { unsettled } = state.live;
    const messages =
        unsettled.length === 0
            ? state.messages
            : [
                  ...state.messages,
                  ...unsettled.map((message) =>
                      withStatus(
                          message,
                          message.role === MessageRole.USER
                              ? MessageStatus.DONE
                              : status,
                          undefined,
                          at,
                      ),
                  ),
              ];
    const live: LiveState = {
        ...state.live,
        unsettled: [],
        searching: NO_SEARCHES,
        turnOpen: false,
    };
    const { leafId } = state;
    const leafIndex = messages.findLastIndex((m) => m.id === leafId);
    const leaf = messages[leafIndex];
    if (outcome === "done" || leaf === undefined) {
        return { messages, leafId, live };
    }
    if (leaf.role === MessageRole.ASSISTANT) {
        const marked = withStatus(leaf, status, failure, at);
        return {
            messages:
                marked === leaf ? messages : messages.with(leafIndex, marked),
            leafId,
            live,
        };
    }
    const closing = outcomeMessage(leaf.id, status, failure, at);
    return { messages: [...messages, closing], leafId: closing.id, live };
}
