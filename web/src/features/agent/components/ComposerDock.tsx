import { useTranslation } from "react-i18next";

import { Button, Tooltip, TooltipContent, TooltipTrigger } from "@/ui";

import type { FailureAction } from "../failure-actions";

export type ComposerDockState =
    | { kind: "rewind"; onRestore: () => void }
    | {
          kind: "failure";
          actions: readonly FailureAction[];
          retryModel: string;
          onRetry: () => void;
          onSwitchModel: () => void;
          onOpenProviderSettings: () => void;
          onNewSession: () => void;
      };

interface ComposerDockProps {
    state: ComposerDockState;
}

/**
 * Rewind notice or the actions a failed last turn offers, docked above the
 * composer textarea; the failure itself shows under its reply.
 */
export function ComposerDock({ state }: ComposerDockProps) {
    const { t } = useTranslation();

    if (state.kind === "rewind") {
        const banner = t("session.rewindBanner");
        return (
            <div className="flex items-center justify-between gap-2 text-small">
                <Tooltip>
                    <TooltipTrigger
                        render={
                            <span className="min-w-0 truncate text-muted-foreground" />
                        }
                    >
                        {banner}
                    </TooltipTrigger>
                    <TooltipContent>{banner}</TooltipContent>
                </Tooltip>
                <Button
                    type="button"
                    size="xs"
                    variant="ghost"
                    onClick={state.onRestore}
                >
                    {t("session.rewindRestore")}
                </Button>
            </div>
        );
    }

    const handlers: Record<FailureAction, () => void> = {
        newSession: state.onNewSession,
        openProviderSettings: state.onOpenProviderSettings,
        retry: state.onRetry,
        switchModel: state.onSwitchModel,
    };
    const labels: Record<FailureAction, string> = {
        newSession: t("sidebar.newSession"),
        openProviderSettings: t("session.openProviderSettings"),
        retry: t("session.retryWithModel", { model: state.retryModel }),
        switchModel: t("session.switchModelRetry"),
    };

    return (
        <div className="flex flex-wrap items-center justify-end gap-1.5 text-small">
            {state.actions.map((action) => (
                <Button
                    key={action}
                    type="button"
                    size="xs"
                    variant={action === "retry" ? "default" : "ghost"}
                    onClick={handlers[action]}
                >
                    {labels[action]}
                </Button>
            ))}
        </div>
    );
}
