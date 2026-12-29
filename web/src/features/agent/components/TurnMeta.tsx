import { useTranslation } from "react-i18next";

import type { ReplyView } from "@/gen/surface/ReplyView";
import type { Usage } from "@/gen/wire/Usage";
import { formatDuration } from "@/ui/lib/format-duration";

import { formatTokenCount } from "../format-token-count";
import { UsagePopover } from "./UsagePopover";

/**
 * The model of a settled reply, how long it took, and the tokens of its turn,
 * as far as each is known; with tokens, it opens their breakdown.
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
        return <span className="px-2 tabular-nums">{text}</span>;
    }
    return (
        <UsagePopover
            label={text}
            usage={usage}
        />
    );
}
