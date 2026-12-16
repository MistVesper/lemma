import { InputDelivery } from "@/gen/lemma/v1/agent_pb";
import type {
    InputDisposition,
    WatchSessionResponse,
} from "@/gen/lemma/v1/agent_pb";

import type {
    ConversationTurn,
    SendBranch,
    TurnStoreSlice,
} from "./active-path";
import { prepareNewTurn, prepareResumedTurn } from "./prepared-turn";
import type { ParsedMessageSnapshot, RewindState } from "./session-rewind";
import { executeActiveTurn } from "./turn-execution";
import type { TurnTarget } from "./turn-target";
import type { UiMessage } from "./ui-message";

export interface SendTurnInputRequest extends TurnTarget {
    sessionId: string;
    content: string;
    delivery: InputDelivery;
    branch?: SendBranch;
}

export interface ActiveTurnPorts {
    patchStore: (
        patch: Partial<TurnStoreSlice & { rewind: RewindState | null }>,
    ) => void;
    sendInput: (
        req: SendTurnInputRequest,
        signal: AbortSignal,
    ) => Promise<{ messageId: string; disposition: InputDisposition }>;
    watchSession: (
        sessionId: string,
        afterSeq: bigint,
        epoch: bigint,
        signal: AbortSignal,
    ) => AsyncIterable<WatchSessionResponse>;
    abortSession: (sessionId: string) => Promise<unknown>;
    reloadSnapshot: (
        sessionId: string,
        isCurrent: () => boolean,
    ) => Promise<ParsedMessageSnapshot | null>;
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
    phase: "sending" | "watching";
    controller: AbortController;
}

/**
 * Owns the active session watch lifecycle: optimistic turn dispatch with
 * rollback on `sendInput` failure, resumed watch attachment, and server-first
 * abort.
 */
export function createActiveTurnRunner(ports: ActiveTurnPorts) {
    let active: LiveWatch | null = null;

    const runWatch = async (
        own: LiveWatch,
        initial: ReturnType<typeof prepareNewTurn>,
        sendStep?: {
            run: (signal: AbortSignal) => Promise<void>;
            onRollback: () => void;
        },
    ): Promise<void> => {
        active = own;
        await executeActiveTurn({
            sessionId: own.sessionId,
            signal: own.controller.signal,
            isCurrent: () => active === own,
            onWatching: () => {
                own.phase = "watching";
            },
            onClearActive: () => {
                active = null;
            },
            initial,
            ports,
            sendStep,
        });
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
            baseSettledTurns: ConversationTurn[];
            previousSettledTurns: ConversationTurn[];
            previousLeafId: string | undefined;
            previousRewind: RewindState | null;
            targetParentId: string | undefined;
            branch: SendBranch;
            target: TurnTarget;
            content: string;
            onRollback?: (() => void) | undefined;
        }): Promise<void> => {
            const prepared = prepareNewTurn(
                input.treeMessages,
                input.targetParentId,
                input.baseSettledTurns,
                input.target.providerId,
                input.target.model,
                input.content,
            );
            await runWatch(
                {
                    sessionId: input.sessionId,
                    phase: "sending",
                    controller: new AbortController(),
                },
                prepared,
                {
                    run: async (signal) => {
                        await ports.sendInput(
                            {
                                ...input.target,
                                sessionId: input.sessionId,
                                content: input.content,
                                delivery: InputDelivery.START,
                                branch: input.branch,
                            },
                            signal,
                        );
                    },
                    onRollback: () => {
                        ports.patchStore({
                            treeMessages: input.treeMessages,
                            leafId: input.previousLeafId,
                            settledTurns: input.previousSettledTurns,
                            liveTurn: null,
                            streaming: false,
                            turnStartedAtMs: null,
                            currentStep: null,
                            reconnecting: false,
                            queuedInputs: [],
                            rewind: input.previousRewind,
                        });
                        input.onRollback?.();
                    },
                },
            );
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
            await runWatch(
                {
                    sessionId: input.sessionId,
                    phase: "watching",
                    controller: new AbortController(),
                },
                prepared,
            );
        },
        abort: async (): Promise<void> => {
            const current = active;
            if (current === null) {
                return;
            }
            if (current.phase === "sending") {
                current.controller.abort();
                await ports.abortSession(current.sessionId).catch(() => {});
                return;
            }
            try {
                await ports.abortSession(current.sessionId);
            } catch (error) {
                if (active === current) {
                    throw error;
                }
                return;
            }
            if (active === current) {
                current.controller.abort();
            }
        },
    };
}
