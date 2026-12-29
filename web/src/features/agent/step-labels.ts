import type { TFunction } from "i18next";

import type { StepLabel } from "@/gen/surface/StepLabel";
import type { StepSummary } from "@/gen/surface/StepSummary";
import type { StepView } from "@/gen/surface/StepView";
import type { ThinkingSummary } from "@/gen/surface/ThinkingSummary";
import type { ToolAction } from "@/gen/surface/ToolAction";
import { formatDuration } from "@/ui/lib/format-duration";

/** Localized short verb badge for a timeline step or detail-pane header. */
export function stepVerb(label: StepLabel, t: TFunction): string {
    switch (label.case) {
        case "thinking":
            return t("agent.thinking");
        case "read":
            return t("agent.verbRead");
        case "write":
            return t("agent.verbWrite");
        case "shell":
            return t("agent.verbShell");
        case "search":
            return t("agent.verbSearch");
        case "fetch":
            return t("agent.verbFetch");
        case "tool":
            return label.value;
    }
}

/** Localized note on a tool that failed; absent for any other step. */
export function stepFailure(step: StepView, t: TFunction): string | undefined {
    if (step.selfHealed) {
        return t("agent.selfHealed");
    }
    return step.isError ? t("agent.toolCall.failed") : undefined;
}

/** Localized line of a collapsed step timeline: its thinking, then its tools. */
export function stepsSummary(
    { thinking, actions }: StepSummary,
    t: TFunction,
): string {
    const parts = actions.map((action) => actionText(action, t));
    if (thinking !== undefined) {
        parts.unshift(thinkingText(thinking, t));
    }
    return parts.join(" · ");
}

function thinkingText(
    { running, totalMs }: ThinkingSummary,
    t: TFunction,
): string {
    if (running) {
        return t("agent.thinkingInProgress");
    }
    return totalMs === undefined
        ? t("agent.thinking")
        : t("agent.thoughtDuration", { duration: formatDuration(totalMs) });
}

function actionText(action: ToolAction, t: TFunction): string {
    switch (action.case) {
        case "read":
            return t("agent.summaryRead", { target: action.value });
        case "wrote":
            return t("agent.summaryWrote", { target: action.value });
        case "ran":
            return t("agent.summaryRan", { target: action.value });
        case "searchedWeb":
            return t("agent.summarySearchedWeb");
        case "fetchedWeb":
            return t("agent.summaryFetchedWeb");
        case "used":
            return action.value;
    }
}
