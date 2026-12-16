import type { UiQueuedInput } from "./turn-step-transition";
import type { UiMessage } from "./ui-message";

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

/** A patch the reducer computes from the current slice. */
export type TurnEventPatch = Partial<TurnEventSlice> & {
    liveItems: UiMessage[];
    completedItems?: UiMessage[] | undefined;
    structural?: boolean | undefined;
};

/** Applies a patch computed from the current slice. */
export type TurnEventSet = (fn: (s: TurnEventSlice) => TurnEventPatch) => void;

/** `slice` with the fields `patch` sets; an absent field keeps its value. */
export function applyTurnEventPatch(
    slice: TurnEventSlice,
    patch: TurnEventPatch,
): TurnEventSlice {
    return {
        liveItems: patch.liveItems,
        currentStep:
            patch.currentStep === undefined
                ? slice.currentStep
                : patch.currentStep,
        queuedInputs: patch.queuedInputs ?? slice.queuedInputs,
    };
}
