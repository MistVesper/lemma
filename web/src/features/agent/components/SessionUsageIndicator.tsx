import { useTranslation } from "react-i18next";

import type { Usage } from "@/gen/wire/Usage";
import { Tooltip, TooltipContent, TooltipTrigger } from "@/ui";

import { formatTokenCount } from "../format-token-count";
import { UsageBreakdown } from "./UsageBreakdown";

interface SessionUsageIndicatorProps {
    /** Prompt tokens of the latest reply on the active path. */
    contextTokens: number | undefined;
    /** Context window of the selected model. */
    contextWindow: number | undefined;
    totalUsage: Usage;
}

/**
 * How much of the selected model's context window the active path fills, or the
 * tokens of the whole session while either number is unknown; hover and focus
 * show the breakdown of the whole session.
 */
export function SessionUsageIndicator({
    contextTokens,
    contextWindow,
    totalUsage,
}: SessionUsageIndicatorProps) {
    const { t } = useTranslation();
    const label =
        contextTokens === undefined || contextWindow === undefined
            ? t("session.usageTokens", {
                  input: formatTokenCount(totalUsage.input),
                  output: formatTokenCount(totalUsage.output),
              })
            : t("session.usageContext", {
                  used: formatTokenCount(contextTokens),
                  limit: formatTokenCount(contextWindow),
              });

    return (
        <Tooltip>
            <TooltipTrigger
                closeOnClick={false}
                render={
                    <button
                        type="button"
                        aria-label={label}
                        className="min-w-0 cursor-default truncate rounded-sm px-1 text-caption text-subtle-foreground tabular-nums outline-none focus-visible:ring-2 focus-visible:ring-brand/60"
                    />
                }
            >
                {label}
            </TooltipTrigger>
            <TooltipContent>
                <div className="flex flex-col gap-1">
                    <span className="font-medium">
                        {t("session.usageTitle")}
                    </span>
                    <UsageBreakdown usage={totalUsage} />
                </div>
            </TooltipContent>
        </Tooltip>
    );
}
