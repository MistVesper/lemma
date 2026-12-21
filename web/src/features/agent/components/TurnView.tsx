import { memo, useCallback, useState } from "react";
import { useTranslation } from "react-i18next";

import type { Message } from "@/gen/lemma/v1/session_pb";
import { FailureLine } from "@/store/failure-notice";
import { Button, cn, formatClockTime, formatDuration, Markdown } from "@/ui";

import { replyState } from "../conversation";
import type { ConversationTurn } from "../conversation";
import { epochMs, messageText } from "../message-text";
import type { TurnStep } from "../step-details";
import { buildStepsSummary, stepVerb } from "../step-labels";
import { StepTimeline } from "./StepTimeline";
import type { StepTimelineRow } from "./StepTimeline";
import { TurnReplyActions } from "./TurnReplyActions";

export interface TurnViewProps {
    turn: ConversationTurn;
    activePaneStepId: string | undefined;
    onInspectStep: (step: TurnStep) => void;
    onInspectCode: (code: string, language: string) => void;
    onRegenerate?:
        | ((turn: ConversationTurn, reply: Message) => void)
        | undefined;
}

const QED_MARK = (
    <span
        aria-hidden="true"
        className="qed-mark"
    />
);

/**
 * Single conversation turn with sticky user card, collapsible step timeline,
 * final reply, and settled actions. Memoized so settled historical turns do not
 * re-render during live-turn streaming deltas or when a live turn starts or
 * ends.
 */
export const TurnView = memo(function TurnView({
    turn,
    activePaneStepId,
    onInspectStep,
    onInspectCode,
    onRegenerate,
}: TurnViewProps) {
    const { t } = useTranslation();
    const [stepsOpen, setStepsOpen] = useState(false);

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

    const userTime = epochMs(turn.userMessage.createdAt);
    const timeLabel =
        userTime === undefined ? undefined : formatClockTime(userTime);

    const reply = turn.finalReply;
    const state = replyState(turn);
    const replyText = reply === undefined ? "" : messageText(reply);
    const showReply = replyText !== "";
    const showAborted = state === "aborted";
    const settledReply = state === "done" ? reply : undefined;
    const footerMeta =
        settledReply === undefined
            ? undefined
            : turnFooterMeta(turn, settledReply);
    const rows: StepTimelineRow[] = turn.steps.map((step) => {
        const meta = step.selfHealed
            ? t("agent.selfHealed")
            : step.isError
              ? t("agent.toolCall.failed")
              : undefined;
        return {
            id: step.id,
            verb: stepVerb(step, t),
            argument:
                step.argument === ""
                    ? step.kind === "thinking"
                        ? t("agent.thinkingInProgress")
                        : (step.toolName ?? "")
                    : step.argument,
            plainArgument: step.plainArgument,
            warn: step.isError,
            active: activePaneStepId === step.id,
            onSelect: () => onInspectStep(step),
            meta,
            via: step.via,
        };
    });

    return (
        <div
            data-turn-id={turn.id}
            className="group/turn flex flex-col"
        >
            <div
                data-follow-sticky=""
                className="sticky top-2.5 z-10 mb-3.5 flex items-baseline gap-4 rounded-lg bg-selected px-3.5 py-2.5 text-reading font-normal text-foreground sm:-mx-3.5"
            >
                <div className="min-w-0 flex-1 wrap-break-word">
                    {messageText(turn.userMessage)}
                </div>
                {timeLabel !== undefined && (
                    <time className="shrink-0 text-caption text-subtle-foreground tabular-nums opacity-0 transition-opacity duration-fast group-focus-within/turn:opacity-100 group-hover/turn:opacity-100">
                        {timeLabel}
                    </time>
                )}
            </div>
            {turn.steps.length > 0 && (
                <div className={cn((showReply || showAborted) && "mb-3")}>
                    <StepTimeline
                        summary={buildStepsSummary(turn.steps, t)}
                        outcome={t("agent.stepCount", {
                            count: turn.steps.length,
                        })}
                        open={stepsOpen}
                        onOpenChange={setStepsOpen}
                        rows={rows}
                    />
                </div>
            )}
            {showReply && (
                <Markdown
                    streaming={state === "streaming"}
                    endMark={state === "done" ? QED_MARK : undefined}
                    renderCodeActions={renderCodeActions}
                >
                    {replyText}
                </Markdown>
            )}
            {settledReply !== undefined && (
                <div className="mt-2">
                    <TurnReplyActions
                        text={replyText}
                        meta={footerMeta}
                        onRegenerate={
                            onRegenerate === undefined
                                ? undefined
                                : () => onRegenerate(turn, settledReply)
                        }
                    />
                </div>
            )}
            {state === "error" && (
                <div className="mt-1.5 text-small text-destructive">
                    <FailureLine
                        failure={reply?.failure}
                        t={t}
                    />
                </div>
            )}
            {reply?.contentFiltered === true && (
                <p className="mt-1.5 text-small text-subtle-foreground">
                    {t("session.contentFiltered")}
                </p>
            )}
            {showAborted && (
                <p className="mt-1.5 text-small text-subtle-foreground">
                    {t("agent.abortedNotice")}
                </p>
            )}
        </div>
    );
});

function turnFooterMeta(
    turn: ConversationTurn,
    reply: Message,
): string | undefined {
    const thinking = reply.blocks.findLast(
        (block) => block.kind.case === "thinking",
    )?.kind;
    const startMs = epochMs(turn.userMessage.createdAt);
    const endMs = epochMs(
        (thinking?.case === "thinking"
            ? thinking.value.finishedAt
            : undefined) ?? reply.createdAt,
    );
    const durationText =
        startMs !== undefined && endMs !== undefined && endMs > startMs
            ? formatDuration(endMs - startMs)
            : undefined;
    const parts = [
        reply.model === "" ? undefined : reply.model,
        durationText,
    ].filter((part): part is string => part !== undefined);
    return parts.length > 0 ? parts.join(" · ") : undefined;
}
