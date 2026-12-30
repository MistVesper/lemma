import type { DetailPatch } from "@/gen/surface/DetailPatch";
import type { StepDetail } from "@/gen/surface/StepDetail";
import type { StepView } from "@/gen/surface/StepView";
import type { SurfaceOutput } from "@/gen/surface/SurfaceOutput";
import type { SurfaceStatus } from "@/gen/surface/SurfaceStatus";
import type { TurnUpdate } from "@/gen/surface/TurnUpdate";
import type { TurnView } from "@/gen/surface/TurnView";

/** What the user opened in the right pane. */
export type PaneSelection =
    | { mode: "step"; stepId: string }
    | { mode: "code"; code: string; language: string }
    | { mode: "tree" }
    | { mode: "params" };

/** What the surface of the open session has reported so far. */
export interface SessionView {
    turns: readonly TurnView[];
    status: SurfaceStatus;
    rightPane: PaneSelection | null;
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
    rightPane: null,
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

/** The step whose detail `selection` shows. */
export function inspectedStepId(
    selection: PaneSelection | null,
): string | null {
    return selection?.mode === "step" ? selection.stepId : null;
}

/** The inspected step, while the active path shows it. */
export function selectInspectedStep({
    turns,
    rightPane,
}: SessionView): StepView | undefined {
    const stepId = inspectedStepId(rightPane);
    if (stepId === null) {
        return undefined;
    }
    for (const { steps } of turns) {
        const step = steps.find(({ id }) => id === stepId);
        if (step !== undefined) {
            return step;
        }
    }
    return undefined;
}

/** The right pane to show; a step only while the active path has it. */
export function selectVisibleRightPane(
    view: SessionView,
): PaneSelection | undefined {
    const { rightPane } = view;
    if (rightPane === null) {
        return undefined;
    }
    switch (rightPane.mode) {
        case "step":
            return selectInspectedStep(view) === undefined
                ? undefined
                : rightPane;
        case "code":
        case "tree":
        case "params":
            return rightPane;
    }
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
