import { memo, useCallback } from "react";
import { useTranslation } from "react-i18next";

import type { ReplyView } from "@/gen/surface/ReplyView";
import type { TurnView as Turn } from "@/gen/surface/TurnView";
import { FailureLine } from "@/store/failure-notice";
import { Button, cn, formatClockTime, formatDuration, Markdown } from "@/ui";

import { StepTimeline } from "./StepTimeline";
import { TurnReplyActions } from "./TurnReplyActions";

export interface TurnViewProps {
    turn: Turn;
    /** The step of this turn whose detail is on screen. */
    activeStepId: string | undefined;
    onInspectStep: (stepId: string) => void;
    onInspectCode: (code: string, language: string) => void;
    /** Asks a question again; absent while no model is selected. */
    onRegenerate: ((questionId: string) => void) | undefined;
}

const QED_MARK = (
    <span
        aria-hidden="true"
        className="qed-mark"
    />
);

/**
 * Single conversation turn with sticky user card, collapsible step timeline,
 * reply, and settled actions. Memoized, so a streamed frame renders only the
 * turn it changes.
 */
export const TurnView = memo(function TurnView({
    turn,
    activeStepId,
    onInspectStep,
    onInspectCode,
    onRegenerate,
}: TurnViewProps) {
    const { t } = useTranslation();

    const renderCodeActions = useCallback(
        (block: { code: string; language: string }) => (
            <Button
                type="button"
                variant="ghost"
                size="xs"
                onClick={() => onInspectCode(block.code, block.language)}
            >
                {t("session.openInPane")}
            </Button>
        ),
        [onInspectCode, t],
    );

    const { questionId, reply, state, steps } = turn;
    const replyText = reply?.text ?? "";
    const showReply = replyText !== "";

    return (
        <div
            data-turn-id={turn.key}
            className="group/turn flex flex-col"
        >
            <div
                data-follow-sticky=""
                className="sticky top-2.5 z-10 mb-3.5 flex items-baseline gap-4 rounded-lg bg-selected px-3.5 py-2.5 text-reading font-normal text-foreground sm:-mx-3.5"
            >
                <div className="min-w-0 flex-1 wrap-break-word">
                    {turn.question}
                </div>
                <time className="shrink-0 text-caption text-subtle-foreground tabular-nums opacity-0 transition-opacity duration-fast group-focus-within/turn:opacity-100 group-hover/turn:opacity-100">
                    {formatClockTime(turn.askedAt)}
                </time>
            </div>
            {steps.length > 0 && (
                <div
                    className={cn(
                        (showReply || state.case === "aborted") && "mb-3",
                    )}
                >
                    <StepTimeline
                        steps={steps}
                        summary={turn.summary}
                        activeStepId={activeStepId}
                        onSelectStep={onInspectStep}
                    />
                </div>
            )}
            {showReply && (
                <Markdown
                    streaming={state.case === "open"}
                    endMark={state.case === "done" ? QED_MARK : undefined}
                    renderCodeActions={renderCodeActions}
                >
                    {replyText}
                </Markdown>
            )}
            {state.case === "done" && reply !== undefined && (
                <div className="mt-2">
                    <TurnReplyActions
                        text={replyText}
                        meta={replyMeta(reply)}
                        onRegenerate={
                            onRegenerate === undefined ||
                            questionId === undefined
                                ? undefined
                                : () => onRegenerate(questionId)
                        }
                    />
                </div>
            )}
            {state.case === "failed" && (
                <div className="mt-1.5 text-small text-destructive">
                    <FailureLine
                        failure={state.value}
                        t={t}
                    />
                </div>
            )}
            {reply?.contentFiltered === true && (
                <p className="mt-1.5 text-small text-subtle-foreground">
                    {t("session.contentFiltered")}
                </p>
            )}
            {state.case === "aborted" && (
                <p className="mt-1.5 text-small text-subtle-foreground">
                    {t("agent.abortedNotice")}
                </p>
            )}
        </div>
    );
});

/** The model of `reply` and how long it took, as far as either is known. */
function replyMeta({ model, elapsedMs }: ReplyView): string | undefined {
    const parts = [
        model,
        elapsedMs === undefined ? undefined : formatDuration(elapsedMs),
    ].filter((part) => part !== undefined);
    return parts.length > 0 ? parts.join(" · ") : undefined;
}
