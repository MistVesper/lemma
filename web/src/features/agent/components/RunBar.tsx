import { useTranslation } from "react-i18next";

import type { RunView } from "@/gen/surface/RunView";
import { Button, cn, formatDuration, StatusDot } from "@/ui";

import { runLabel } from "../active-session-chrome";
import { useStopwatch } from "../useStopwatch";

/**
 * Status of the active run with a stop button; its label shimmers while the
 * engine is connected. It owns the ticking elapsed time, so the composer around
 * it renders only when the run changes.
 */
export function RunBar({ run, onStop }: { run: RunView; onStop: () => void }) {
    const { t } = useTranslation();
    const elapsed = useStopwatch(run.startedAt);

    return (
        <div className="flex items-center gap-2 text-small">
            <StatusDot tone={run.reconnecting ? "warning" : "live"} />
            <span className="min-w-0 flex-1 truncate text-text">
                <span className={cn(!run.reconnecting && "shimmer-text")}>
                    {runLabel(run, t)}
                </span>
            </span>
            {run.queuedCount > 0 && (
                <span className="shrink-0 text-caption text-text-secondary tabular-nums">
                    {t("agent.queuedCount", { count: run.queuedCount })}
                </span>
            )}
            {elapsed !== undefined && (
                <span className="shrink-0 text-caption text-text-tertiary tabular-nums">
                    {formatDuration(elapsed, true)}
                </span>
            )}
            <Button
                type="button"
                size="xs"
                variant="ghost"
                onClick={onStop}
            >
                {t("agent.stopShort")}
            </Button>
        </div>
    );
}
