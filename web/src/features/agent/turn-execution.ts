import { groupTurns, toLiveTurn } from "./active-path";
import type { ActiveTurnPorts } from "./active-turn";
import { createFrameBatcher } from "./frame-batcher";
import { prepareResumedTurn } from "./prepared-turn";
import type { PreparedTurn } from "./prepared-turn";
import { createTurnEventReducer } from "./turn-event-reducer";
import { applyTurnEventPatch } from "./turn-event-slice";
import type { LiveStep } from "./turn-event-slice";
import type { UiQueuedInput } from "./turn-step-transition";
import { hydrateToolResults, settleStreamingMessage } from "./ui-message";
import type { UiMessage } from "./ui-message";
import {
    applyTerminalOutcome,
    consumeWatchWithReconnect,
} from "./watch-reconnect";

export interface TurnExecutionContext {
    sessionId: string;
    signal: AbortSignal;
    isCurrent: () => boolean;
    onWatching: () => void;
    onClearActive: () => void;
    initial: PreparedTurn;
    ports: ActiveTurnPorts;
    sendStep?:
        | {
              run: (signal: AbortSignal) => Promise<void>;
              onRollback: () => void;
          }
        | undefined;
}

/**
 * Executes a single active or resumed turn stream, batching deltas by frame
 * while keeping `settledTurns` references untouched until turn completion.
 */
export async function executeActiveTurn(
    ctx: TurnExecutionContext,
): Promise<void> {
    const { sessionId, signal, isCurrent, ports, initial, sendStep } = ctx;
    let preTree = initial.preTree;
    let settledTurns = initial.baseSettledTurns;
    let completedItems: UiMessage[] = [];
    let liveItems = initial.liveItems;
    let currentStep: LiveStep = null;
    let queuedInputs: UiQueuedInput[] = [];
    let leafId: string | undefined = initial.patch.leafId;
    const flags = {
        structuralDirty: false,
        snapshotSettled: false,
        rolledBack: false,
    };

    ports.patchStore({ ...initial.patch, rewind: null });

    const batcher = createFrameBatcher(() => {
        if (!isCurrent() || flags.snapshotSettled) {
            return;
        }
        const liveTurn = toLiveTurn(liveItems);
        if (!flags.structuralDirty) {
            ports.patchStore({ liveTurn, currentStep });
            return;
        }
        flags.structuralDirty = false;
        ports.patchStore({
            treeMessages: mergeTree(preTree, completedItems, liveItems),
            leafId,
            settledTurns,
            liveTurn,
            currentStep,
            queuedInputs,
        });
    });

    const buildReducer = (prep: PreparedTurn) =>
        createTurnEventReducer({
            set: (fn) => {
                if (!isCurrent() || flags.snapshotSettled) {
                    return;
                }
                const slice = { liveItems, currentStep, queuedInputs };
                const patch = fn(slice);
                ({ liveItems, currentStep, queuedInputs } = applyTurnEventPatch(
                    slice,
                    patch,
                ));
                if (patch.completedItems !== undefined) {
                    completedItems = [
                        ...completedItems,
                        ...patch.completedItems,
                    ];
                    settledTurns = [
                        ...settledTurns,
                        ...groupTurns(patch.completedItems),
                    ];
                }
                if (patch.structural === true) {
                    flags.structuralDirty = true;
                }
            },
            providerId: prep.providerId,
            model: prep.model,
            initialId: prep.aiTempId,
            userPlaceholderId: prep.userPlaceholderId,
            onUserStarted: (messageId) => {
                ports.onUserMessageStarted?.(sessionId, messageId);
            },
            onLeafChanged: (nextLeaf) => {
                leafId = nextLeaf;
            },
        });

    let reducer = buildReducer(initial);
    const outcome: { status: "done" | "error" | "aborted" } = {
        status: "done",
    };

    const applySnapshot = async (): Promise<boolean> => {
        batcher.cancel();
        const snap = await ports.reloadSnapshot(sessionId, isCurrent);
        if (snap === null || !isCurrent()) {
            return false;
        }
        if (snap.activeMessageId === undefined) {
            flags.snapshotSettled = true;
            ports.patchStore({
                treeMessages: snap.treeMessages,
                leafId: snap.leafId,
                settledTurns: snap.settledTurns,
                liveTurn: null,
            });
            return false;
        }
        const resumed = prepareResumedTurn(
            snap.treeMessages,
            snap.activeMessageId,
            snap.leafId,
        );
        preTree = resumed.preTree;
        settledTurns = resumed.baseSettledTurns;
        completedItems = [];
        liveItems = resumed.liveItems;
        leafId = resumed.patch.leafId;
        currentStep = null;
        reducer = buildReducer(resumed);
        ports.patchStore(resumed.patch);
        return true;
    };

    try {
        if (sendStep !== undefined) {
            try {
                await sendStep.run(signal);
            } catch (cause) {
                if (signal.aborted) {
                    outcome.status = "aborted";
                    reducer.updateCurrent({ status: "aborted" });
                    batcher.flushNow();
                    return;
                }
                flags.rolledBack = true;
                batcher.cancel();
                if (isCurrent()) {
                    ctx.onClearActive();
                    sendStep.onRollback();
                }
                throw cause;
            }
        }
        ctx.onWatching();
        await consumeWatchWithReconnect({
            signal,
            openStream: (afterSeq, epoch) =>
                ports.watchSession(sessionId, afterSeq, epoch, signal),
            applyBatch: (events) => {
                let hasStructural = false;
                for (const event of events) {
                    if (event.kind.case === "turnError") {
                        outcome.status = "error";
                    } else if (event.kind.case === "turnAborted") {
                        outcome.status = "aborted";
                    } else if (event.kind.case === "turnDone") {
                        outcome.status = "done";
                    }
                    if (reducer.applyEvent(event)) {
                        hasStructural = true;
                    }
                }
                if (hasStructural) {
                    batcher.flushNow();
                } else {
                    batcher.scheduleDelta();
                }
            },
            onReset: async () => {
                await applySnapshot();
            },
            onTerminalOutcome: (last) => {
                applyTerminalOutcome(last, outcome, reducer);
                batcher.flushNow();
            },
            onEmptyEnd: applySnapshot,
            onAborted: () => {
                outcome.status = "aborted";
                reducer.updateCurrent({ status: "aborted" });
                batcher.flushNow();
            },
            onFailed: (cause) => {
                outcome.status = "error";
                reducer.updateCurrent({
                    status: "error",
                    error: ports.failedText(cause),
                });
                batcher.flushNow();
            },
            onReconnecting: (reconnecting) => {
                batcher.flushNow();
                if (isCurrent()) {
                    ports.patchStore({ reconnecting });
                }
            },
        });
    } finally {
        batcher.cancel();
        if (!flags.rolledBack && isCurrent()) {
            ctx.onClearActive();
            if (flags.snapshotSettled) {
                ports.patchStore({
                    liveTurn: null,
                    streaming: false,
                    turnStartedAtMs: null,
                    currentStep: null,
                    reconnecting: false,
                    queuedInputs: [],
                });
            } else {
                const finalizedLive = hydrateToolResults(
                    liveItems.map((it) =>
                        it.status === "streaming"
                            ? settleStreamingMessage(
                                  it,
                                  outcome.status,
                                  undefined,
                              )
                            : it,
                    ),
                );
                ports.patchStore({
                    treeMessages: mergeTree(
                        preTree,
                        completedItems,
                        finalizedLive,
                    ),
                    leafId,
                    settledTurns: [
                        ...settledTurns,
                        ...groupTurns(finalizedLive),
                    ],
                    liveTurn: null,
                    streaming: false,
                    turnStartedAtMs: null,
                    currentStep: null,
                    reconnecting: false,
                    queuedInputs: [],
                });
            }
            ports.onTurnOutcome?.(sessionId, outcome.status);
        }
    }
}

function mergeTree(
    preTree: UiMessage[],
    completed: UiMessage[],
    live: UiMessage[],
): UiMessage[] {
    const tail = [...completed, ...live];
    const tailIds = new Set(tail.map((m) => m.id));
    return [...preTree.filter((m) => !tailIds.has(m.id)), ...tail];
}
