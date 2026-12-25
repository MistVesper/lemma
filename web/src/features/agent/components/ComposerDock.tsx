import { useTranslation } from "react-i18next";

import type { DockView } from "@/gen/surface/DockView";
import type { FailureAction } from "@/gen/surface/FailureAction";
import { Button, Tooltip, TooltipContent, TooltipTrigger } from "@/ui";

interface ComposerDockProps {
    dock: DockView;
    /** Name of the model a retry runs on. */
    retryModel: string;
    onCancelRewind: () => void;
    onRetry: () => void;
    onSwitchModel: () => void;
    onOpenProviderSettings: () => void;
    onNewSession: () => void;
}

/**
 * Rewind notice or the actions a failed last turn offers, docked above the
 * composer textarea; the failure itself shows under its reply.
 */
export function ComposerDock({
    dock,
    retryModel,
    onCancelRewind,
    onRetry,
    onSwitchModel,
    onOpenProviderSettings,
    onNewSession,
}: ComposerDockProps) {
    const { t } = useTranslation();

    if (dock.case === "rewinding") {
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
                    onClick={onCancelRewind}
                >
                    {t("session.rewindRestore")}
                </Button>
            </div>
        );
    }

    const handlers: Record<FailureAction, () => void> = {
        newSession: onNewSession,
        openProviderSettings: onOpenProviderSettings,
        retry: onRetry,
        switchModel: onSwitchModel,
    };
    const labels: Record<FailureAction, string> = {
        newSession: t("sidebar.newSession"),
        openProviderSettings: t("session.openProviderSettings"),
        retry: t("session.retryWithModel", { model: retryModel }),
        switchModel: t("session.switchModelRetry"),
    };

    return (
        <div className="flex flex-wrap items-center justify-end gap-1.5 text-small">
            {dock.value.actions.map((action) => (
                <Button
                    key={action}
                    type="button"
                    size="xs"
                    variant={action === "retry" ? "default" : "ghost"}
                    className="max-w-full min-w-0"
                    onClick={handlers[action]}
                >
                    <span className="truncate">{labels[action]}</span>
                </Button>
            ))}
        </div>
    );
}
