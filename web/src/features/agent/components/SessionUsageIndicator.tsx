import { useTranslation } from "react-i18next";

import type { Usage } from "@/gen/wire/Usage";

import { formatTokenCount } from "../format-token-count";
import { UsagePopover } from "./UsagePopover";

interface SessionUsageIndicatorProps {
    /** Prompt tokens of the latest reply on the active path. */
    contextTokens: number | undefined;
    /** Context window of the selected model. */
    contextWindow: number | undefined;
    totalUsage: Usage;
}

/**
 * How much of the selected model's context window the active path fills, or the
 * tokens of the whole session while either number is unknown; it opens the
 * breakdown of the whole session.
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
        <UsagePopover
            label={label}
            usage={totalUsage}
        />
    );
}
