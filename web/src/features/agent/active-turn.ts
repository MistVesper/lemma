import { InputDelivery } from "@/gen/lemma/v1/agent_pb";
import type { InputDisposition, SessionEvent } from "@/gen/lemma/v1/agent_pb";

import { prepareNewTurn, prepareResumedTurn } from "./active-path";
import type { PreparedTurn, TurnStoreSlice } from "./active-path";
import { createTurnEventReducer } from "./turn-event-reducer";
import type { UiMessage } from "./ui-message";
import { consumeWatchWithReconnect } from "./watch-reconnect";

export interface SendTurnInputRequest {
    sessionId: string;
    content: string;
    providerId: string;
    model: string;
    delivery: InputDelivery;
    parentId?: string | undefined;
}

/**
 * Seam callbacks provided once by the session store to drive RPC and state
 * patches.
 */
export interface ActiveTurnPorts {
    patchStore: (
        patch:
            | Partial<TurnStoreSlice & { rewind: null }>
            | ((s: TurnStoreSlice) => Partial<TurnStoreSlice>),
    ) => void;
    sendInput: (
        req: SendTurnInputRequest,
        signal: AbortSignal,
    ) => Promise<{ messageId: string; disposition: InputDisposition }>;
    watchSession: (
        sessionId: string,
        afterSeq: bigint,
        signal: AbortSignal,
    ) => AsyncIterable<{ event?: SessionEvent | undefined }>;
    abortSession: (sessionId: string) => Promise<unknown>;
    reload: (sessionId: string, isCurrent: () => boolean) => Promise<void>;
    failedText: (cause: unknown) => string;
    onUserMessageStarted?:
        | ((sessionId: string, messageId: string) => void)
        | undefined;
    onTurnOutcome?:
        | ((sessionId: string, outcome: "done" | "error" | "aborted") => void)
        | undefined;
}

interface LiveWatch {
    sessionId: string;
    controller: AbortController;
}

/**
 * Owns the single active session watch lifecycle: optimistic prep, event
 * reduction, reconnection, and abort.
 */
export function createActiveTurnRunner(ports: ActiveTurnPorts) {
    let active: LiveWatch | null = null;

    const execute = async (
        sessionId: string,
        own: LiveWatch,
        prepared: PreparedTurn,
        beforeWatch?: (signal: AbortSignal) => Promise<void>,
    ): Promise<void> => {
        active = own;
        const isCurrent = () => active === own;
        ports.patchStore({ ...prepared.patch, rewind: null });

        const reducer = createTurnEventReducer({
            set: (fn) => {
                if (!isCurrent()) {
                    return;
                }
                ports.patchStore((s) => {
                    const patch = fn(s);
                    const liveItems = patch.items.slice(prepared.baseCount);
                    const liveIds = new Set(liveItems.map((m) => m.id));
                    return {
                        ...patch,
                        treeMessages: [
                            ...prepared.preTree.filter(
                                (m) => !liveIds.has(m.id),
                            ),
                            ...liveItems,
                        ],
                    };
                });
            },
            providerId: prepared.providerId,
            model: prepared.model,
            initialId: prepared.aiTempId,
            userPlaceholderId: prepared.userPlaceholderId,
            onUserStarted: (messageId) => {
                ports.onUserMessageStarted?.(sessionId, messageId);
            },
            onStepStarted: (messageId) => {
                if (isCurrent()) {
                    ports.patchStore({ leafId: messageId });
                }
            },
        });

        const outcome: {
            handled: boolean;
            status: "done" | "error" | "aborted";
        } = { handled: false, status: "done" };
        try {
            if (beforeWatch !== undefined) {
                try {
                    await beforeWatch(own.controller.signal);
                } catch (cause) {
                    outcome.handled = true;
                    if (own.controller.signal.aborted) {
                        outcome.status = "aborted";
                        reducer.updateCurrent({ status: "aborted" });
                    } else {
                        outcome.status = "error";
                        reducer.updateCurrent({
                            status: "error",
                            error: ports.failedText(cause),
                        });
                    }
                    return;
                }
            }
            await consumeWatchWithReconnect({
                signal: own.controller.signal,
                openStream: (afterSeq) =>
                    ports.watchSession(
                        sessionId,
                        afterSeq,
                        own.controller.signal,
                    ),
                applyEvent: (event) => {
                    if (event?.kind.case === "turnError") {
                        outcome.status = "error";
                    } else if (event?.kind.case === "turnAborted") {
                        outcome.status = "aborted";
                    } else if (event?.kind.case === "turnDone") {
                        outcome.status = "done";
                    }
                    reducer.applyEvent(event);
                },
                onAborted: () => {
                    outcome.handled = true;
                    outcome.status = "aborted";
                    reducer.updateCurrent({ status: "aborted" });
                },
                onFailed: (cause) => {
                    outcome.handled = true;
                    outcome.status = "error";
                    reducer.updateCurrent({
                        status: "error",
                        error: ports.failedText(cause),
                    });
                },
                onReconnecting: (reconnectingOffset) => {
                    if (isCurrent()) {
                        ports.patchStore({ reconnectingOffset });
                    }
                },
            });
            if (isCurrent() && !outcome.handled) {
                await ports.reload(sessionId, isCurrent).catch(() => {});
            }
        } finally {
            if (isCurrent()) {
                active = null;
                ports.patchStore({
                    streaming: false,
                    turnStartedAtMs: null,
                    currentStep: null,
                    reconnectingOffset: null,
                    queuedInputs: [],
                });
                ports.onTurnOutcome?.(sessionId, outcome.status);
            }
        }
    };

    return {
        isWatching: (sessionId: string): boolean =>
            active?.sessionId === sessionId,
        cancel: (): void => {
            active?.controller.abort();
            active = null;
        },
        send: async (input: {
            sessionId: string;
            treeMessages: UiMessage[];
            targetParentId: string | undefined;
            requestParentId: string | undefined;
            providerId: string;
            model: string;
            content: string;
        }): Promise<void> => {
            const prepared = prepareNewTurn(
                input.treeMessages,
                input.targetParentId,
                input.providerId,
                input.model,
                input.content,
            );
            const own: LiveWatch = {
                sessionId: input.sessionId,
                controller: new AbortController(),
            };
            await execute(input.sessionId, own, prepared, async (signal) => {
                await ports.sendInput(
                    {
                        sessionId: input.sessionId,
                        content: input.content,
                        providerId: input.providerId,
                        model: input.model,
                        delivery: InputDelivery.START,
                        parentId: input.requestParentId,
                    },
                    signal,
                );
            });
        },
        watch: async (input: {
            sessionId: string;
            treeMessages: UiMessage[];
            activeMessageId: string;
            fallbackParentId?: string | undefined;
        }): Promise<void> => {
            const prepared = prepareResumedTurn(
                input.treeMessages,
                input.activeMessageId,
                input.fallbackParentId,
            );
            const own: LiveWatch = {
                sessionId: input.sessionId,
                controller: new AbortController(),
            };
            await execute(input.sessionId, own, prepared);
        },
        abort: async (): Promise<void> => {
            const current = active;
            if (current === null) {
                return;
            }
            current.controller.abort();
            await ports.abortSession(current.sessionId).catch(() => {});
        },
    };
}
