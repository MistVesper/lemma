import { useTranslation } from "react-i18next";

import { FailureLine } from "@/store/failure-notice";
import { Button, Empty, EmptyContent, EmptyDescription, Skeleton } from "@/ui";

import { useActiveSessionStore } from "../store";
import { TurnView } from "./TurnView";
import type { TurnViewProps } from "./TurnView";

type ActiveSessionStageBodyProps = Pick<
    TurnViewProps,
    "onInspectStep" | "onInspectCode" | "onRegenerate"
>;

/**
 * The turns of the open session, or its loading skeleton or retryable load
 * error. It holds the subscription to the turns, so streamed frames render only
 * this part of the stage.
 */
export function ActiveSessionStageBody(
    turnActions: ActiveSessionStageBodyProps,
) {
    const { t } = useTranslation();
    const turns = useActiveSessionStore((state) => state.turns);
    const phase = useActiveSessionStore((state) => state.status.phase);
    const reconnecting = useActiveSessionStore(
        (state) => state.status.run?.reconnecting === true,
    );
    const inspectedStepId = useActiveSessionStore(
        (state) => state.inspectedStepId,
    );
    const retryLoad = useActiveSessionStore((state) => state.retryLoad);

    if (phase.case === "loading" && turns.length === 0) {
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

    return (
        <div className="flex flex-col gap-6">
            {turns.map((turn) => (
                <TurnView
                    key={turn.key}
                    turn={turn}
                    activeStepId={
                        turn.steps.find(({ id }) => id === inspectedStepId)?.id
                    }
                    {...turnActions}
                />
            ))}
            {phase.case === "loadFailed" && (
                <Empty>
                    <EmptyDescription>
                        <FailureLine
                            failure={phase.value}
                            t={t}
                        />
                    </EmptyDescription>
                    <EmptyContent>
                        <Button
                            type="button"
                            variant="outline"
                            onClick={retryLoad}
                        >
                            {t("common.retry")}
                        </Button>
                    </EmptyContent>
                </Empty>
            )}
            {reconnecting && (
                <p className="text-small text-warning">
                    {t("agent.reconnecting")}
                </p>
            )}
        </div>
    );
}
