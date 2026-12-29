import { memo, useCallback } from "react";
import type { ReactNode } from "react";
import { useTranslation } from "react-i18next";

import type { TurnView as Turn } from "@/gen/surface/TurnView";
import { FailureLine } from "@/store/failure-notice";
import { Markdown } from "@/ui/composites/Markdown";
import { Message } from "@/ui/composites/Message";
import { formatClockTime } from "@/ui/lib/format-duration";
import { Button } from "@/ui/primitives/button";
import { StatusDot } from "@/ui/primitives/status-dot";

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

const END_MARK = <StatusDot tone="completion" />;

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

    const { reply, state, steps } = turn;
    const replyText = reply?.text ?? "";

    return (
        <div
            data-turn-id={turn.key}
            className="scroll-mt-4"
        >
            <Message
                question={turn.question}
                time={formatClockTime(turn.askedAt)}
                actions={settledActions(
                    turn,
                    onRegenerate,
                    t("agent.abortedNotice"),
                )}
            >
                {steps.length > 0 && (
                    <StepTimeline
                        steps={steps}
                        summary={turn.summary}
                        live={state.case === "open"}
                        activeStepId={activeStepId}
                        onSelectStep={onInspectStep}
                    />
                )}
                {replyText !== "" && (
                    <Markdown
                        streaming={state.case === "open"}
                        endMark={state.case === "done" ? END_MARK : undefined}
                        renderCodeActions={renderCodeActions}
                    >
                        {replyText}
                    </Markdown>
                )}
                {state.case === "failed" && (
                    <div className="text-small text-danger">
                        <FailureLine
                            failure={state.value}
                            t={t}
                        />
                    </div>
                )}
                {reply?.contentFiltered === true && (
                    <p className="text-small text-text-tertiary">
                        {t("session.contentFiltered")}
                    </p>
                )}
            </Message>
        </div>
    );
});

function settledActions(
    { questionId, reply, state, usage }: Turn,
    onRegenerate: ((questionId: string) => void) | undefined,
    abortedNotice: string,
): ReactNode {
    const regenerate =
        onRegenerate === undefined || questionId === undefined
            ? undefined
            : () => onRegenerate(questionId);

    if (state.case === "done" && reply !== undefined) {
        return (
            <TurnReplyActions
                text={reply.text}
                meta={
                    <TurnMeta
                        reply={reply}
                        usage={usage}
                    />
                }
                onRegenerate={regenerate}
            />
        );
    }
    if (state.case === "aborted") {
        return (
            <>
                <p className="text-small">{abortedNotice}</p>
                <TurnReplyActions
                    text={reply?.text ?? ""}
                    meta={undefined}
                    onRegenerate={regenerate}
                />
            </>
        );
    }
    return undefined;
}
