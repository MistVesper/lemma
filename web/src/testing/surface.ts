import type { StepView } from "@/gen/surface/StepView";
import type { TurnView } from "@/gen/surface/TurnView";

/** A finished `shell` step. */
export const surfaceStep = (init: Partial<StepView> = {}): StepView => ({
    id: "a1:0",
    label: { case: "shell" },
    argument: "ls",
    plainArgument: false,
    state: "done",
    isError: false,
    selfHealed: false,
    ...init,
});

/** An answered turn without steps. */
export const surfaceTurn = (init: Partial<TurnView> = {}): TurnView => ({
    key: "u1",
    questionId: "u1",
    question: "Question",
    askedAt: 0,
    state: { case: "done" },
    pending: false,
    steps: [],
    summary: { actions: [] },
    ...init,
});
