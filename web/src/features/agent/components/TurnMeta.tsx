import { useTranslation } from "react-i18next";

import type { ReplyView } from "@/gen/surface/ReplyView";
import type { Usage } from "@/gen/wire/Usage";
import { formatDuration, Tooltip, TooltipContent, TooltipTrigger } from "@/ui";

import { formatTokenCount } from "../format-token-count";
import { UsageBreakdown } from "./UsageBreakdown";

/**
 * The model of a settled reply, how long it took, and the tokens of its turn,
 * as far as each is known; with tokens, hover and focus show their breakdown.
 */
export function TurnMeta({
    reply: { model, elapsedMs },
    usage,
}: {
    reply: ReplyView;
    usage: Usage | undefined;
}) {
    const { t } = useTranslation();
    const text = [
        model,
        elapsedMs === undefined ? undefined : formatDuration(elapsedMs),
        usage === undefined
            ? undefined
            : t("session.usageTokens", {
                  input: formatTokenCount(usage.input),
                  output: formatTokenCount(usage.output),
              }),
    ]
        .filter((part) => part !== undefined)
        .join(" · ");

    if (text === "") {
        return null;
    }
    if (usage === undefined) {
        return <span className="px-1 tabular-nums">{text}</span>;
    }
    return (
        <Tooltip>
            <TooltipTrigger
                closeOnClick={false}
                render={
                    <button
                        type="button"
                        aria-label={text}
                        className="cursor-default rounded-sm px-1 text-left tabular-nums outline-none focus-visible:ring-2 focus-visible:ring-brand/60"
                    />
                }
            >
                {text}
            </TooltipTrigger>
            <TooltipContent>
                <UsageBreakdown usage={usage} />
            </TooltipContent>
        </Tooltip>
    );
}
