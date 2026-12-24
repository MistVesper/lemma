import { useTranslation } from "react-i18next";

import type { RunView } from "@/gen/surface/RunView";
import { Button, cn, formatDuration } from "@/ui";

import { runLabel } from "../active-session-chrome";
import { useStopwatch } from "../useStopwatch";

/**
 * Status of the active run with a stop button. It owns the ticking elapsed
 * time, so the composer around it renders only when the run changes.
 */
export function RunBar({ run, onStop }: { run: RunView; onStop: () => void }) {
    const { t } = useTranslation();
    const elapsed = useStopwatch(run.startedAt);

    return (
        <div className="flex items-center gap-2 border-b border-border bg-muted/60 px-3 py-1.5 text-small">
            <span
                aria-hidden="true"
                className={cn(
                    "shrink-0",
                    run.reconnecting
                        ? "size-1.5 rounded-full bg-warning"
                        : "live-dot",
                )}
            />
            <span className="min-w-0 flex-1 truncate text-foreground">
                {runLabel(run, t)}
            </span>
            {run.queuedCount > 0 && (
                <span className="shrink-0 text-caption text-muted-foreground tabular-nums">
                    {t("agent.queuedCount", { count: run.queuedCount })}
                </span>
            )}
            {elapsed !== undefined && (
                <span className="shrink-0 text-caption text-subtle-foreground tabular-nums">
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
