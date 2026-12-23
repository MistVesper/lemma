import { useTranslation } from "react-i18next";

import { FailureNotice } from "@/store/failure-notice";
import type { LoadState } from "@/store/loaded-hook";
import { Button, Empty, EmptyContent, EmptyDescription, Skeleton } from "@/ui";

import type { ClientMessage } from "../client-message";
import type { ConversationTurn } from "../conversation";
import type { TurnStep } from "../step-details";
import { TurnView } from "./TurnView";

interface ActiveSessionStageBodyProps {
    loadState: LoadState;
    settledTurns: readonly ConversationTurn[];
    liveTurn: ConversationTurn | null;
    inspectedStepId: string | undefined;
    reconnecting: boolean;
    onRetryLoad: () => void;
    onInspectStep: (step: TurnStep) => void;
    onInspectCode: (code: string, language: string) => void;
    onRegenerate: (turn: ConversationTurn, reply: ClientMessage) => void;
}

/**
 * Renders the active session's loading skeleton, retryable load error, or
 * physically isolated `settledTurns` and `liveTurn` list.
 */
export function ActiveSessionStageBody({
    loadState,
    settledTurns,
    liveTurn,
    inspectedStepId,
    reconnecting,
    onRetryLoad,
    onInspectStep,
    onInspectCode,
    onRegenerate,
}: ActiveSessionStageBodyProps) {
    const { t } = useTranslation();

    if (loadState.status === "loading") {
        return (
            <output
                aria-label={t("common.loading")}
                className="flex flex-col gap-4"
            >
                <Skeleton className="h-11 w-full" />
                <Skeleton className="h-24 w-full" />
            </output>
        );
    }

    if (loadState.status === "error") {
        return (
            <Empty>
                <EmptyDescription>
                    <FailureNotice
                        cause={loadState.error}
                        t={t}
                    />
                </EmptyDescription>
                <EmptyContent>
                    <Button
                        type="button"
                        variant="outline"
                        onClick={onRetryLoad}
                    >
                        {t("common.retry")}
                    </Button>
                </EmptyContent>
            </Empty>
        );
    }

    return (
        <div className="flex flex-col gap-6">
            {settledTurns.map((turn) => (
                <TurnView
                    key={turn.id}
                    turn={turn}
                    activePaneStepId={stepIdForTurn(turn, inspectedStepId)}
                    onInspectStep={onInspectStep}
                    onInspectCode={onInspectCode}
                    onRegenerate={onRegenerate}
                />
            ))}
            {liveTurn !== null && (
                <TurnView
                    key={liveTurn.id}
                    turn={liveTurn}
                    activePaneStepId={stepIdForTurn(liveTurn, inspectedStepId)}
                    onInspectStep={onInspectStep}
                    onInspectCode={onInspectCode}
                    onRegenerate={onRegenerate}
                />
            )}
            {reconnecting && (
                <p className="text-small text-warning">
                    {t("agent.reconnecting")}
                </p>
            )}
        </div>
    );
}

function stepIdForTurn(
    turn: ConversationTurn,
    inspectedId: string | undefined,
): string | undefined {
    return inspectedId !== undefined &&
        turn.steps.some((step) => step.id === inspectedId)
        ? inspectedId
        : undefined;
}
