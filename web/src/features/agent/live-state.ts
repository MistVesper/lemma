import type { QueuedInput } from "@/gen/wire/QueuedInput";
import type { TurnOutcome } from "@/gen/wire/TurnOutcome";
import type { ClientFailure } from "@/rpc/errors";

import type { ClientMessage } from "./client-message";
import { outcomeMessage, withStatus } from "./partial-message";

/** What the client tracks while it watches a session run. */
export interface LiveState {
    /** The optimistic user message, the streaming step, or running tool results. */
    unsettled: readonly ClientMessage[];
    /** Built-in web searches the streaming step started and has not finished. */
    searching: ReadonlySet<string>;
    queued: readonly QueuedInput[];
    reconnecting: boolean;
    /**
     * The current turn has not received its `turnDone`, `turnAborted`, or
     * `turnError`.
     */
    turnOpen: boolean;
}

/**
 * The settled messages, the active leaf, and the live run that a session watch
 * updates; `messages` never holds an ID of `live.unsettled`.
 */
export interface WatchState {
    messages: readonly ClientMessage[];
    leafId: string | undefined;
    live: LiveState;
}

export type TurnOutcomeKind = TurnOutcome["case"];

/** The searches of a step that runs none. */
export const NO_SEARCHES: ReadonlySet<string> = new Set();

/** The live state of a run whose turn is open with `unsettled` messages. */
export function openLive(unsettled: readonly ClientMessage[]): LiveState {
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
    failure: ClientFailure | undefined,
    at: number,
): WatchState {
    if (!state.live.turnOpen) {
        return state;
    }
    const { unsettled } = state.live;
    const messages =
        unsettled.length === 0
            ? state.messages
            : [
                  ...state.messages,
                  ...unsettled.map((message) =>
                      withStatus(
                          message,
                          message.role === "user" ? "done" : outcome,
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
    if (leaf.role === "assistant") {
        const marked = withStatus(leaf, outcome, failure, at);
        return {
            messages:
                marked === leaf ? messages : messages.with(leafIndex, marked),
            leafId,
            live,
        };
    }
    const closing = outcomeMessage(leaf.id, outcome, failure, at);
    return { messages: [...messages, closing], leafId: closing.id, live };
}
