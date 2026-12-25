import { useId, useState } from "react";
import { useTranslation } from "react-i18next";

import type { StepSummary } from "@/gen/surface/StepSummary";
import type { StepView } from "@/gen/surface/StepView";
import { ChevronRightIcon, cn } from "@/ui";

import { stepFailure, stepsSummary, stepVerb } from "../step-labels";

interface StepTimelineProps {
    steps: readonly StepView[];
    summary: StepSummary;
    /** The step whose detail is on screen. */
    activeStepId: string | undefined;
    onSelectStep: (stepId: string) => void;
}

function StepRow({
    step,
    active,
    onSelect,
}: {
    step: StepView;
    active: boolean;
    onSelect: () => void;
}) {
    const { t } = useTranslation();
    const failure = stepFailure(step, t);

    return (
        <button
            type="button"
            data-active={active ? "" : undefined}
            onClick={onSelect}
            className="flex w-full cursor-pointer items-center gap-2.5 rounded-md px-2.5 py-1.5 text-left transition-colors duration-fast outline-none hover:bg-accent focus-visible:ring-2 focus-visible:ring-brand/60 data-active:bg-selected"
        >
            <span
                className={cn(
                    "w-16 shrink-0 truncate text-caption font-medium",
                    step.isError ? "text-warning" : "text-muted-foreground",
                )}
            >
                {stepVerb(step.label, t)}
            </span>
            <span
                className={cn(
                    "min-w-0 flex-1 truncate text-foreground",
                    step.plainArgument
                        ? "text-small"
                        : "font-mono text-caption",
                )}
            >
                {step.argument === ""
                    ? t("agent.thinkingInProgress")
                    : step.argument}
            </span>
            {step.via !== undefined && (
                <span className="shrink-0 text-caption text-subtle-foreground">
                    {step.via}
                </span>
            )}
            {failure !== undefined && (
                <span className="shrink-0 text-caption text-subtle-foreground tabular-nums">
                    {failure}
                </span>
            )}
        </button>
    );
}

/**
 * Collapsible step summary bar expanding into compact step rows; it stays as
 * the user left it while its turn streams and after the turn ends.
 */
export function StepTimeline({
    steps,
    summary,
    activeStepId,
    onSelectStep,
}: StepTimelineProps) {
    const { t } = useTranslation();
    const listId = useId();
    const [open, setOpen] = useState(false);
    const hasUnhealedFailure = steps.some(
        (step) => step.isError && !step.selfHealed,
    );

    return (
        <div
            data-slot="step-timeline"
            data-open={open}
            className="flex flex-col"
        >
            <button
                type="button"
                aria-expanded={open}
                aria-controls={listId}
                onClick={() => setOpen(!open)}
                className="flex w-full cursor-pointer items-center gap-2 rounded-md px-2 py-1.5 text-left text-small text-muted-foreground transition-colors duration-fast outline-none hover:bg-accent hover:text-foreground focus-visible:ring-2 focus-visible:ring-brand/60"
            >
                <span
                    className={cn(
                        "inline-flex shrink-0 transition-transform duration-fast ease-enter motion-reduce:transition-none",
                        open && "rotate-90",
                    )}
                >
                    <ChevronRightIcon
                        aria-hidden="true"
                        className="size-3.5"
                    />
                </span>
                <span className="min-w-0 flex-1 truncate font-medium">
                    {stepsSummary(summary, t)}
                </span>
                {hasUnhealedFailure && !open && (
                    <span className="shrink-0 text-caption text-warning">
                        {t("agent.toolCall.failed")}
                    </span>
                )}
                <span className="shrink-0 text-caption text-subtle-foreground tabular-nums">
                    {t("agent.stepCount", { count: steps.length })}
                </span>
            </button>
            <div
                id={listId}
                className="grid-collapse"
                data-open={open}
                inert={!open}
            >
                <div>
                    <div className="flex flex-col gap-0.5 pt-1">
                        {steps.map((step) => (
                            <StepRow
                                key={step.id}
                                step={step}
                                active={step.id === activeStepId}
                                onSelect={() => onSelectStep(step.id)}
                            />
                        ))}
                    </div>
                </div>
            </div>
        </div>
    );
}
