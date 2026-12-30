import type { TFunction } from "i18next";

import type { DockView } from "@/gen/surface/DockView";
import type { FailureAction } from "@/gen/surface/FailureAction";
import type { RunView } from "@/gen/surface/RunView";

/**
 * `dock` as the composer shows it: a failed turn offers only the actions that
 * `available` allows now, and no notice at all without an action.
 */
export function visibleDock(
    dock: DockView | undefined,
    available: { retry: boolean; switchModel: boolean },
): DockView | undefined {
    if (dock?.case !== "turnFailed") {
        return dock;
    }
    const { questionId } = dock.value;
    const isAvailable: Record<FailureAction, boolean> = {
        newSession: true,
        openProviderSettings: true,
        retry: available.retry && questionId !== undefined,
        switchModel: available.switchModel,
    };
    const actions = dock.value.actions.filter((action) => isAvailable[action]);
    return actions.length === 0
        ? undefined
        : { case: "turnFailed", value: { ...dock.value, actions } };
}

/** Localized text of what `run` is doing. */
export function runLabel(run: RunView, t: TFunction): string {
    if (run.reconnecting) {
        return t("agent.reconnecting");
    }
    if (run.runningTool !== undefined) {
        return t("agent.runningTool", { name: run.runningTool });
    }
    return run.replying
        ? t("agent.replyingInProgress")
        : t("agent.thinkingInProgress");
}
