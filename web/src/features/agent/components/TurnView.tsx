import { memo, useCallback } from "react";
import { useTranslation } from "react-i18next";

import type { TurnView as Turn } from "@/gen/surface/TurnView";
import { FailureLine } from "@/store/failure-notice";
import { Button, cn, formatClockTime, Markdown } from "@/ui";

import { StepTimeline } from "./StepTimeline";
import { TurnMeta } from "./TurnMeta";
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
 * Single conversation turn: the question in a bubble at the right edge, then
 * the collapsible step timeline, reply, and settled actions. Memoized, so a
 * streamed frame renders only the turn it changes.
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
    const regenerate =
        onRegenerate === undefined || questionId === undefined
            ? undefined
            : () => onRegenerate(questionId);

    return (
        <div
            data-turn-id={turn.key}
            className="group/turn flex scroll-mt-4 flex-col"
        >
            <div className="mb-3.5 flex flex-row-reverse items-end gap-2">
                <div className="max-w-82/100 rounded-xl bg-fill px-4 py-2.5 text-reading wrap-break-word whitespace-pre-wrap text-text">
                    {turn.question}
                </div>
                <time className="shrink-0 pb-1 text-caption text-text-tertiary tabular-nums opacity-0 transition-opacity duration-fast group-hover/turn:opacity-100 group-has-focus-visible/turn:opacity-100">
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
                        meta={
                            <TurnMeta
                                reply={reply}
                                usage={turn.usage}
                            />
                        }
                        onRegenerate={regenerate}
                    />
                </div>
            )}
            {state.case === "failed" && (
                <div className="mt-1.5 text-small text-danger">
                    <FailureLine
                        failure={state.value}
                        t={t}
                    />
                </div>
            )}
            {reply?.contentFiltered === true && (
                <p className="mt-1.5 text-small text-text-tertiary">
                    {t("session.contentFiltered")}
                </p>
            )}
            {state.case === "aborted" && (
                <div className="mt-1.5 flex flex-wrap items-center gap-x-2 gap-y-1">
                    <p className="text-small text-text-tertiary">
                        {t("agent.abortedNotice")}
                    </p>
                    <TurnReplyActions
                        text={replyText}
                        meta={undefined}
                        onRegenerate={regenerate}
                    />
                </div>
            )}
        </div>
    );
});
