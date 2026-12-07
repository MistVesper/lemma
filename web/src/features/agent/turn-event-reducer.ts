import { timestampDate } from "@bufbuild/protobuf/wkt";

import type {
    SessionEvent,
    StepStarted,
    TurnStarted,
} from "@/gen/lemma/v1/agent_pb";

import {
    appendStartedTurn,
    appendToolOutputDelta,
    applyStartedStep,
    bindPlaceholderTurn,
    nextRunningToolStep,
    normalizeId,
    settleToolCall,
    toUiQueuedInput,
} from "./turn-step-transition";
import type { UiQueuedInput } from "./turn-step-transition";
import {
    appendToolCall,
    applyTextBlockDelta,
    applyThinkingBlockDelta,
    settleStreamingMessage,
} from "./ui-message";
import type { UiMessage } from "./ui-message";

export type { UiQueuedInput };

/** Live execution phase shown while an assistant turn is streaming. */
export type LiveStep =
    | { kind: "thinking" }
    | { kind: "tool"; name: string }
    | null;

/** The slice of active session state the reducer reads and patches. */
export interface TurnEventSlice {
    items: UiMessage[];
    currentStep: LiveStep;
    reconnectingOffset: number | null;
    queuedInputs: UiQueuedInput[];
}

/** Applies a patch computed from the current slice. */
export type TurnEventSet = (
    fn: (s: TurnEventSlice) => Partial<TurnEventSlice> & { items: UiMessage[] },
) => void;

/**
 * Applies a session watch stream's events to the active session items and
 * queue.
 */
export interface TurnEventReducer {
    applyEvent: (event?: SessionEvent) => void;
    updateCurrent: (patch: Partial<UiMessage>) => void;
}

export interface TurnEventReducerOptions {
    set: TurnEventSet;
    providerId: string;
    model: string;
    initialId: string;
    userPlaceholderId?: string | undefined;
    onUserStarted: (messageId: string, parentId?: string) => void;
    onStepStarted?: ((messageId: string) => void) | undefined;
}

/**
 * Creates the reducer for one session watch lifecycle, tracking active turns
 * and steps.
 */
export function createTurnEventReducer({
    set,
    providerId: initialProviderId,
    model: initialModel,
    initialId,
    userPlaceholderId,
    onUserStarted,
    onStepStarted,
}: TurnEventReducerOptions): TurnEventReducer {
    let currentId = initialId;
    let pendingPlaceholderId = userPlaceholderId;
    let activeProviderId = initialProviderId;
    let activeModel = initialModel;

    const patchCurrent = (
        fn: (it: UiMessage) => UiMessage,
        extra: (it: UiMessage) => Partial<TurnEventSlice>,
    ) => {
        set((s) => {
            let sliceExtra: Partial<TurnEventSlice> = {};
            const items = s.items.map((it) => {
                if (it.id !== currentId) {
                    return it;
                }
                const next = fn(it);
                sliceExtra = extra(next);
                return next;
            });
            return { items, ...sliceExtra };
        });
    };

    const updateCurrent = (patch: Partial<UiMessage>) => {
        patchCurrent(
            (it) => ({ ...it, ...patch }),
            (next) =>
                next.status === "streaming" ? {} : { currentStep: null },
        );
    };

    const finishReply = (
        at: number | undefined,
        status: UiMessage["status"],
        patch: Partial<UiMessage> = {},
    ) => {
        patchCurrent(
            (it) => settleStreamingMessage(it, status, at, patch),
            () => ({ currentStep: null }),
        );
    };

    const syncModel = (providerId: string, model: string) => {
        if (providerId !== "") {
            activeProviderId = providerId;
        }
        if (model !== "") {
            activeModel = model;
        }
    };

    const startTurn = (value: TurnStarted, at: number | undefined) => {
        const parentId = normalizeId(value.parentId);
        syncModel(value.providerId, value.model);
        if (pendingPlaceholderId !== undefined) {
            const placeholderId = pendingPlaceholderId;
            pendingPlaceholderId = undefined;
            set((s) => ({
                currentStep: null,
                items: bindPlaceholderTurn(
                    s.items,
                    placeholderId,
                    value,
                    activeProviderId,
                    activeModel,
                    at,
                ),
            }));
            onUserStarted(value.messageId, parentId);
            return;
        }
        const aiTempId = `${value.messageId}:ai`;
        const prevAssistantId = currentId;
        currentId = aiTempId;
        set((s) => ({
            currentStep: null,
            items: appendStartedTurn(
                s.items,
                prevAssistantId,
                aiTempId,
                value,
                activeProviderId,
                activeModel,
                at,
            ),
        }));
        onUserStarted(value.messageId, parentId);
        onStepStarted?.(aiTempId);
    };

    const startStep = (value: StepStarted, at: number | undefined) => {
        syncModel(value.providerId, value.model);
        const prevId = currentId;
        currentId = value.messageId;
        set((s) => ({
            currentStep: null,
            items: applyStartedStep(
                s.items,
                prevId,
                value,
                activeProviderId,
                activeModel,
                at,
            ),
        }));
        onStepStarted?.(value.messageId);
    };

    const applyEvent = (event?: SessionEvent) => {
        const kind = event?.kind;
        if (kind === undefined) {
            return;
        }
        const at =
            event?.occurredAt === undefined
                ? undefined
                : timestampDate(event.occurredAt).getTime();
        switch (kind.case) {
            case "turnStarted":
                startTurn(kind.value, at);
                break;
            case "stepStarted":
                startStep(kind.value, at);
                break;
            case "blockDelta": {
                const { blockIndex, part } = kind.value;
                if (part.case === "text") {
                    patchCurrent(
                        (it) =>
                            applyTextBlockDelta(
                                it,
                                blockIndex,
                                part.value.content,
                                at,
                            ),
                        () => ({ currentStep: null }),
                    );
                } else if (part.case === "thinking") {
                    patchCurrent(
                        (it) =>
                            applyThinkingBlockDelta(
                                it,
                                blockIndex,
                                part.value.content,
                                at,
                            ),
                        () => ({ currentStep: { kind: "thinking" } }),
                    );
                }
                break;
            }
            case "toolCallStarted":
                patchCurrent(
                    (it) =>
                        appendToolCall(
                            it,
                            {
                                id: kind.value.callId,
                                name: kind.value.name,
                                arguments: kind.value.arguments,
                            },
                            at,
                        ),
                    () => ({
                        currentStep: { kind: "tool", name: kind.value.name },
                    }),
                );
                break;
            case "toolCallUpdated":
                patchCurrent(
                    (it) =>
                        appendToolOutputDelta(
                            it,
                            kind.value.callId,
                            kind.value.outputDelta,
                        ),
                    () => ({}),
                );
                break;
            case "toolCallFinished":
                patchCurrent(
                    (it) => settleToolCall(it, kind.value, at),
                    (next) => ({ currentStep: nextRunningToolStep(next) }),
                );
                break;
            case "queueUpdated":
                set((s) => ({
                    items: s.items,
                    queuedInputs: kind.value.items.map(toUiQueuedInput),
                }));
                break;
            case "turnDone":
                finishReply(at, "done");
                break;
            case "turnAborted":
                finishReply(at, "aborted");
                break;
            case "turnError":
                finishReply(at, "error", {
                    error:
                        kind.value.message === ""
                            ? undefined
                            : kind.value.message,
                });
                break;
            case undefined:
                break;
        }
    };

    return { applyEvent, updateCurrent };
}
