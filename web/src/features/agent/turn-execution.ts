import { timestampNow } from "@bufbuild/protobuf/wkt";

import type { SessionEvent } from "@/gen/lemma/v1/agent_pb";
import type { Failure } from "@/gen/lemma/v1/errors_pb";
import type { Message } from "@/gen/lemma/v1/session_pb";

import type { ActiveTurnPorts } from "./active-turn";
import { createFrameBatcher } from "./frame-batcher";
import { closeTurn, openLive } from "./live-state";
import type { TurnOutcomeKind, WatchState } from "./live-state";
import { applySessionEvent } from "./session-event";
import { consumeWatchWithReconnect } from "./watch-reconnect";

export interface TurnExecutionContext {
    sessionId: string;
    signal: AbortSignal;
    isCurrent: () => boolean;
    onWatching: () => void;
    onClearActive: () => void;
    initial: WatchState;
    ports: ActiveTurnPorts;
    sendStep?:
        | {
              user: Message;
              run: (signal: AbortSignal) => Promise<string>;
              onRollback: () => void;
          }
        | undefined;
}

/**
 * Executes a single sent or resumed turn stream over a `WatchState`: events
 * with structure commit at once, while text, thinking, and tool output deltas
 * commit once per frame.
 */
export async function executeActiveTurn(
    ctx: TurnExecutionContext,
): Promise<void> {
    const { sessionId, signal, isCurrent, ports, sendStep } = ctx;
    let state = ctx.initial;
    let outcome: TurnOutcomeKind = "done";

    const commit = () => {
        if (isCurrent()) {
            ports.patchStore({
                messages: state.messages,
                leafId: state.leafId,
                live: state.live,
            });
        }
    };
    const batcher = createFrameBatcher(commit);
    const commitNow = () => {
        batcher.cancel();
        commit();
    };
    const close = (kind: TurnOutcomeKind, failure: Failure | undefined) => {
        outcome = kind;
        state = closeTurn(state, kind, failure, timestampNow());
        commitNow();
    };
    const finish = () => {
        batcher.cancel();
        if (isCurrent()) {
            ctx.onClearActive();
            ports.patchStore({
                messages: state.messages,
                leafId: state.leafId,
                live: null,
            });
            ports.onTurnOutcome?.(sessionId, outcome);
        }
    };

    ports.patchStore({
        messages: state.messages,
        leafId: state.leafId,
        live: state.live,
        rewind: null,
    });

    if (sendStep !== undefined) {
        let messageId: string;
        try {
            messageId = await sendStep.run(signal);
        } catch (cause) {
            if (!signal.aborted) {
                if (isCurrent()) {
                    ctx.onClearActive();
                    sendStep.onRollback();
                }
                throw cause;
            }
            close("aborted", undefined);
            finish();
            return;
        }
        state = {
            messages: state.messages,
            leafId: messageId,
            live: openLive([{ ...sendStep.user, id: messageId }]),
        };
        commitNow();
    }
    ctx.onWatching();
    try {
        await consumeWatchWithReconnect({
            signal,
            openStream: (afterSeq, epoch) =>
                ports.watchSession(sessionId, afterSeq, epoch, signal),
            applyBatch: (events) => {
                let structural = false;
                for (const event of events) {
                    state = applySessionEvent(state, event);
                    const { kind } = event;
                    outcome = terminalOutcome(kind) ?? outcome;
                    if (kind.case === "turnStarted") {
                        ports.onUserMessageStarted?.(
                            sessionId,
                            kind.value.messageId,
                        );
                    }
                    structural ||=
                        kind.case !== "blockDelta" &&
                        kind.case !== "toolCallUpdated";
                }
                if (structural) {
                    commitNow();
                } else {
                    batcher.scheduleDelta();
                }
            },
            onRestart: async () => {
                batcher.cancel();
                const snap = await ports.reloadSnapshot(sessionId, isCurrent);
                if (snap === null) {
                    return false;
                }
                state = {
                    messages: snap.messages,
                    leafId: snap.leafId,
                    live: openLive([]),
                };
                commit();
                return snap.activeMessageId !== undefined;
            },
            onEnd: (lastOutcome) => {
                if (!state.live.turnOpen) {
                    return;
                }
                const last = lastOutcome?.kind;
                switch (last?.case) {
                    case "error":
                        close("error", last.value.failure);
                        break;
                    case "aborted":
                        close("aborted", undefined);
                        break;
                    default:
                        close("done", undefined);
                }
            },
            onAborted: () => close("aborted", undefined),
            onFailed: (failure) => close("error", failure),
            onReconnecting: (reconnecting) => {
                state = { ...state, live: { ...state.live, reconnecting } };
                commitNow();
            },
        });
    } finally {
        finish();
    }
}

function terminalOutcome(
    kind: SessionEvent["kind"],
): TurnOutcomeKind | undefined {
    switch (kind.case) {
        case "turnDone":
            return "done";
        case "turnAborted":
            return "aborted";
        case "turnError":
            return "error";
        default:
            return undefined;
    }
}
