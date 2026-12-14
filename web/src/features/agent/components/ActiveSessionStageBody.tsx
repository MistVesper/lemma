import { useTranslation } from "react-i18next";

import { errorText } from "@/i18n/error-text";
import type { LoadState } from "@/store/loaded-hook";
import { Button, Empty, EmptyContent, EmptyDescription, Skeleton } from "@/ui";

import type { ConversationTurn } from "../active-path";
import type { TurnStep } from "../step-details";
import type { UiMessage } from "../ui-message";
import { TurnView } from "./TurnView";

interface ActiveSessionStageBodyProps {
    loadState: LoadState;
    settledTurns: readonly ConversationTurn[];
    liveTurn: ConversationTurn | null;
    inspectedStepId: string | undefined;
    streaming: boolean;
    reconnecting: boolean;
    onRetryLoad: () => void;
    onInspectStep: (step: TurnStep) => void;
    onInspectCode: (code: string, language: string) => void;
    onRegenerate: (turn: ConversationTurn, reply: UiMessage) => void;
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
    streaming,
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
                    {errorText(loadState.error, t)}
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
                    streaming={streaming}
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
                    streaming={streaming}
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
