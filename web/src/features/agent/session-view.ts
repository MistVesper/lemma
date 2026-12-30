import type { DetailPatch } from "@/gen/surface/DetailPatch";
import type { StepDetail } from "@/gen/surface/StepDetail";
import type { StepView } from "@/gen/surface/StepView";
import type { SurfaceOutput } from "@/gen/surface/SurfaceOutput";
import type { SurfaceStatus } from "@/gen/surface/SurfaceStatus";
import type { TurnUpdate } from "@/gen/surface/TurnUpdate";
import type { TurnView } from "@/gen/surface/TurnView";

/** What the surface of the open session has reported so far. */
export interface SessionView {
    turns: readonly TurnView[];
    status: SurfaceStatus;
    inspectedStepId: string | null;
    /** Content of the inspected step; null until the surface reports it. */
    inspectedDetail: StepDetail | null;
}

/** The view of a session before its surface has reported anything. */
export const EMPTY_VIEW: SessionView = {
    turns: [],
    status: {
        phase: { case: "loading" },
        control: "active",
        edit: { case: "blocked", value: "notLoaded" },
        pathCount: 0,
        treeRevision: 0,
    },
    inspectedStepId: null,
    inspectedDetail: null,
};

/**
 * What `output` changes in `view`. Unchanged turns and an unchanged status keep
 * their identity, so streamed frames reach only the subscribers of the turns.
 */
export function outputPatch(
    view: SessionView,
    output: SurfaceOutput,
): Pick<SessionView, "turns" | "status" | "inspectedDetail"> {
    return {
        turns: updatedTurns(view.turns, output.turns),
        status:
            JSON.stringify(view.status) === JSON.stringify(output.status)
                ? view.status
                : output.status,
        inspectedDetail: patchedDetail(view.inspectedDetail, output.detail),
    };
}

/** The inspected step, while the active path shows it. */
export function selectInspectedStep({
    turns,
    inspectedStepId,
}: SessionView): StepView | undefined {
    if (inspectedStepId === null) {
        return undefined;
    }
    for (const { steps } of turns) {
        const step = steps.find(({ id }) => id === inspectedStepId);
        if (step !== undefined) {
            return step;
        }
    }
    return undefined;
}

function updatedTurns(
    turns: readonly TurnView[],
    update: TurnUpdate | undefined,
): readonly TurnView[] {
    return update === undefined
        ? turns
        : [...turns.slice(0, update.keep), ...update.tail];
}

function patchedDetail(
    shown: StepDetail | null,
    patch: DetailPatch | undefined,
): StepDetail | null {
    if (patch === undefined) {
        return shown;
    }
    if (patch.case === "replace") {
        return patch.value;
    }
    return shown?.case === "prose" || shown?.case === "output"
        ? { ...shown, value: shown.value + patch.value }
        : shown;
}
