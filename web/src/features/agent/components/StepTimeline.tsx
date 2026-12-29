import { useState } from "react";
import { useTranslation } from "react-i18next";

import type { StepSummary } from "@/gen/surface/StepSummary";
import type { StepView } from "@/gen/surface/StepView";
import { Disclosure } from "@/ui/composites/Disclosure";
import { ListRow } from "@/ui/composites/ListRow";
import { cn } from "@/ui/lib/cn";
import { formatDuration } from "@/ui/lib/format-duration";
import { ShimmerText } from "@/ui/primitives/shimmer-text";

import { stepFailure, stepsSummary, stepVerb } from "../step-labels";

interface StepTimelineProps {
    steps: readonly StepView[];
    summary: StepSummary;
    /** Whether the turn is open, so its unfinished steps still run. */
    live: boolean;
    /** The step whose detail is on screen. */
    activeStepId: string | undefined;
    onSelectStep: (stepId: string) => void;
}

function StepRow({
    step,
    running,
    active,
    onSelect,
}: {
    step: StepView;
    running: boolean;
    active: boolean;
    onSelect: () => void;
}) {
    const { t } = useTranslation();
    const outcome = stepFailure(step, t) ?? stepDuration(step);

    return (
        <ListRow
            active={active}
            onClick={onSelect}
            leading={
                <span
                    className={cn(
                        "w-14 truncate text-caption",
                        step.isError ? "text-warning" : "text-text-tertiary",
                    )}
                >
                    {stepVerb(step.label, t)}
                </span>
            }
            title={
                <span
                    className={cn(
                        !step.plainArgument && "font-mono text-caption",
                    )}
                >
                    <ShimmerText active={running}>
                        {step.argument === ""
                            ? t("agent.thinkingInProgress")
                            : step.argument}
                    </ShimmerText>
                </span>
            }
            meta={
                step.via === undefined && outcome === undefined ? undefined : (
                    <>
                        {step.via !== undefined && <span>{step.via}</span>}
                        {outcome !== undefined && <span>{outcome}</span>}
                    </>
                )
            }
        />
    );
}

/**
 * One quiet line that names the steps of a turn and expands into a row per
 * step; its text shimmers while a step runs. It stays as the user left it while
 * its turn streams and after the turn ends.
 */
export function StepTimeline({
    steps,
    summary,
    live,
    activeStepId,
    onSelectStep,
}: StepTimelineProps) {
    const { t } = useTranslation();
    const [open, setOpen] = useState(false);
    const isRunning = (step: StepView) => live && step.state === "running";
    const hasUnhealedFailure = steps.some(
        (step) => step.isError && !step.selfHealed,
    );

    return (
        <div data-slot="step-timeline">
            <Disclosure
                open={open}
                onOpenChange={setOpen}
                label={
                    <ShimmerText active={steps.some(isRunning)}>
                        {stepsSummary(summary, t)}
                    </ShimmerText>
                }
                meta={
                    <>
                        {hasUnhealedFailure && !open && (
                            <span className="text-warning">
                                {t("agent.toolCall.failed")}
                            </span>
                        )}
                        <span>
                            {t("agent.stepCount", { count: steps.length })}
                        </span>
                    </>
                }
            >
                <div className="flex flex-col">
                    {steps.map((step) => (
                        <StepRow
                            key={step.id}
                            step={step}
                            running={isRunning(step)}
                            active={step.id === activeStepId}
                            onSelect={() => onSelectStep(step.id)}
                        />
                    ))}
                </div>
            </Disclosure>
        </div>
    );
}

function stepDuration({ startedAt, finishedAt }: StepView): string | undefined {
    return startedAt === undefined || finishedAt === undefined
        ? undefined
        : formatDuration(Math.max(0, finishedAt - startedAt));
}
