import { timestampDate } from "@bufbuild/protobuf/wkt";

import type {
    SessionEvent,
    StepStarted,
    TurnStarted,
} from "@/gen/lemma/v1/agent_pb";
import type { Message } from "@/gen/lemma/v1/session_pb";

import { contentEventPatch } from "./turn-content-event";
import {
    applySettledMessage,
    applyStartedStep,
    bindPlaceholderTurn,
    buildStartedTurnPair,
    finalizePriorTurnItems,
    nextRunningToolStep,
    normalizeId,
    toUiQueuedInput,
} from "./turn-step-transition";
import type { UiQueuedInput } from "./turn-step-transition";
import { settleStreamingMessage, toUiMessage } from "./ui-message";
import type { UiMessage } from "./ui-message";

export type { UiQueuedInput };

/** Live execution phase shown while an assistant turn is streaming. */
export type LiveStep =
    | { kind: "thinking" }
    | { kind: "tool"; name: string }
    | null;

/** The slice of active session state the reducer reads and patches. */
export interface TurnEventSlice {
    liveItems: UiMessage[];
    currentStep: LiveStep;
    queuedInputs: UiQueuedInput[];
}

/** Applies a patch computed from the current slice. */
export type TurnEventSet = (
    fn: (
        s: TurnEventSlice,
    ) => Partial<TurnEventSlice> & {
        liveItems: UiMessage[];
        completedItems?: UiMessage[] | undefined;
        structural?: boolean | undefined;
    },
) => void;

/**
 * Applies a session watch stream's events to the active live turn items and
 * queue.
 */
export interface TurnEventReducer {
    applyEvent: (event?: SessionEvent) => boolean;
    updateCurrent: (patch: Partial<UiMessage>) => void;
}

export interface TurnEventReducerOptions {
    set: TurnEventSet;
    providerId: string;
    model: string;
    initialId: string;
    userPlaceholderId?: string | undefined;
    onUserStarted: (messageId: string, parentId?: string) => void;
    onLeafChanged?: ((leafId: string) => void) | undefined;
}

/**
 * Creates the reducer for one session watch lifecycle, keeping `liveItems`
 * scoped strictly to the active turn and emitting `completedItems` only when a
 * queued follow-up or steer turn starts.
 */
export function createTurnEventReducer({
    set,
    providerId: initialProviderId,
    model: initialModel,
    initialId,
    userPlaceholderId,
    onUserStarted,
    onLeafChanged,
}: TurnEventReducerOptions): TurnEventReducer {
    let currentId = initialId;
    let pendingPlaceholderId = userPlaceholderId;
    let activeProviderId = initialProviderId;
    let activeModel = initialModel;

    const patchCurrent = (
        fn: (it: UiMessage) => UiMessage,
        extra: (it: UiMessage) => Partial<TurnEventSlice>,
        structural = false,
    ) => {
        set((s) => {
            let sliceExtra: Partial<TurnEventSlice> = {};
            const liveItems = s.liveItems.map((it) => {
                if (it.id !== currentId) {
                    return it;
                }
                const next = fn(it);
                sliceExtra = extra(next);
                return next;
            });
            return { liveItems, ...sliceExtra, structural };
        });
    };

    const updateCurrent = (patch: Partial<UiMessage>) => {
        patchCurrent(
            (it) => ({ ...it, ...patch }),
            (next) =>
                next.status === "streaming" ? {} : { currentStep: null },
            true,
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
            true,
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
                structural: true,
                liveItems: bindPlaceholderTurn(
                    s.liveItems,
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
            structural: true,
            completedItems: finalizePriorTurnItems(
                s.liveItems,
                prevAssistantId,
                at,
            ),
            liveItems: buildStartedTurnPair(
                aiTempId,
                value,
                activeProviderId,
                activeModel,
                at,
            ),
        }));
        onUserStarted(value.messageId, parentId);
        onLeafChanged?.(aiTempId);
    };

    const startStep = (value: StepStarted, at: number | undefined) => {
        syncModel(value.providerId, value.model);
        const prevId = currentId;
        currentId = value.messageId;
        set((s) => ({
            currentStep: null,
            structural: true,
            liveItems: applyStartedStep(
                s.liveItems,
                prevId,
                value,
                activeProviderId,
                activeModel,
                at,
            ),
        }));
        onLeafChanged?.(value.messageId);
    };

    const settleMessage = (
        proto: Message | undefined,
        at: number | undefined,
    ) => {
        if (proto === undefined) {
            return;
        }
        const settled = toUiMessage(proto);
        syncModel(settled.providerId, settled.model);
        set((s) => {
            const res = applySettledMessage(
                s.liveItems,
                currentId,
                pendingPlaceholderId,
                settled,
                at,
            );
            currentId = res.nextCurrentId;
            if (res.clearedPlaceholder) {
                pendingPlaceholderId = undefined;
            }
            const active = res.items.find((it) => it.id === currentId);
            const extra =
                settled.role === "tool"
                    ? { currentStep: nextRunningToolStep(active) }
                    : {};
            return { liveItems: res.items, ...extra, structural: true };
        });
        if (settled.role === "user") {
            onUserStarted(settled.id, settled.parentId);
        } else {
            onLeafChanged?.(settled.id);
        }
    };

    const applyEvent = (event?: SessionEvent): boolean => {
        const kind = event?.kind;
        if (kind === undefined || kind.case === undefined) {
            return false;
        }
        const at =
            event?.occurredAt === undefined
                ? undefined
                : timestampDate(event.occurredAt).getTime();
        switch (kind.case) {
            case "turnStarted":
                startTurn(kind.value, at);
                return true;
            case "stepStarted":
                startStep(kind.value, at);
                return true;
            case "messageSettled":
                settleMessage(kind.value.message, at);
                return true;
            case "queueUpdated":
                set((s) => ({
                    liveItems: s.liveItems,
                    queuedInputs: kind.value.items.map(toUiQueuedInput),
                    structural: true,
                }));
                return true;
            case "turnDone":
                finishReply(at, "done");
                return true;
            case "turnAborted":
                finishReply(at, "aborted");
                return true;
            case "turnError":
                finishReply(at, "error", {
                    error:
                        kind.value.message === ""
                            ? undefined
                            : kind.value.message,
                });
                return true;
            default: {
                const isDelta =
                    kind.case === "blockDelta" ||
                    kind.case === "toolCallUpdated";
                const patch = contentEventPatch(kind, at);
                if (patch !== undefined) {
                    patchCurrent(patch.apply, patch.extra, !isDelta);
                }
                return !isDelta;
            }
        }
    };

    return { applyEvent, updateCurrent };
}
