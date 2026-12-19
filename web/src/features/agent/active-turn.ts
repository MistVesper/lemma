import { timestampNow } from "@bufbuild/protobuf/wkt";

import { InputDelivery } from "@/gen/lemma/v1/agent_pb";
import type {
    InputDisposition,
    WatchSessionResponse,
} from "@/gen/lemma/v1/agent_pb";
import type { Failure } from "@/gen/lemma/v1/errors_pb";
import type { Message } from "@/gen/lemma/v1/session_pb";

import { openLive } from "./live-state";
import type { LiveState, WatchState } from "./live-state";
import { userMessage } from "./partial-message";
import type { SendBranch } from "./send-parent";
import type { ParsedMessageSnapshot, RewindState } from "./session-rewind";
import { executeActiveTurn } from "./turn-execution";
import type { TurnTarget } from "./turn-target";

export interface SendTurnInputRequest extends TurnTarget {
    sessionId: string;
    content: string;
    delivery: InputDelivery;
    branch?: SendBranch;
}

/** The active session fields a turn watch writes. */
export interface WatchPatch {
    messages?: readonly Message[];
    leafId?: string | undefined;
    live?: LiveState | null;
    rewind?: RewindState | null;
}

export interface ActiveTurnPorts {
    patchStore: (patch: WatchPatch) => void;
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
    failedText: (failure: Failure) => string;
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
        initial: WatchState,
        sendStep?: {
            user: Message;
            run: (signal: AbortSignal) => Promise<string>;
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
            messages: readonly Message[];
            previousLeafId: string | undefined;
            previousRewind: RewindState | null;
            targetParentId: string | undefined;
            branch: SendBranch;
            target: TurnTarget;
            content: string;
            onRollback: () => void;
        }): Promise<void> => {
            const user = userMessage(
                crypto.randomUUID(),
                input.targetParentId,
                input.content,
                timestampNow(),
            );
            await runWatch(
                {
                    sessionId: input.sessionId,
                    phase: "sending",
                    controller: new AbortController(),
                },
                {
                    messages: input.messages,
                    leafId: user.id,
                    live: openLive([user]),
                },
                {
                    user,
                    run: async (signal) => {
                        const res = await ports.sendInput(
                            {
                                ...input.target,
                                sessionId: input.sessionId,
                                content: input.content,
                                delivery: InputDelivery.START,
                                branch: input.branch,
                            },
                            signal,
                        );
                        return res.messageId;
                    },
                    onRollback: () => {
                        ports.patchStore({
                            leafId: input.previousLeafId,
                            live: null,
                            rewind: input.previousRewind,
                        });
                        input.onRollback();
                    },
                },
            );
        },
        watch: async (input: {
            sessionId: string;
            messages: readonly Message[];
            leafId: string | undefined;
        }): Promise<void> => {
            await runWatch(
                {
                    sessionId: input.sessionId,
                    phase: "watching",
                    controller: new AbortController(),
                },
                {
                    messages: input.messages,
                    leafId: input.leafId,
                    live: openLive([]),
                },
            );
        },
        abort: async (): Promise<void> => {
            const current = active;
            if (current === null) {
                return;
            }
            if (current.phase === "sending") {
                current.controller.abort();
                await ports.abortSession(current.sessionId);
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
