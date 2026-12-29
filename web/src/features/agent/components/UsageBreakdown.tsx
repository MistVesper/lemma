import type { ParseKeys } from "i18next";
import { useTranslation } from "react-i18next";

import type { Usage } from "@/gen/wire/Usage";
import { cn } from "@/ui/lib/cn";

import { formatExactTokenCount } from "../format-token-count";

/** The parts of a `Usage`, each part of `input` or `output` right below it. */
const ROWS: readonly {
    part: keyof Usage;
    label: ParseKeys;
    nested: boolean;
}[] = [
    { part: "input", label: "session.usageInput", nested: false },
    { part: "cache_read", label: "session.usageCacheRead", nested: true },
    { part: "cache_write", label: "session.usageCacheWrite", nested: true },
    { part: "output", label: "session.usageOutput", nested: false },
    { part: "reasoning", label: "session.usageReasoning", nested: true },
];

/** Exact token counts of `usage`, leaving out the parts nobody reported. */
export function UsageBreakdown({ usage }: { usage: Usage }) {
    const { t } = useTranslation();

    return (
        <dl className="flex flex-col gap-1">
            {ROWS.map(({ part, label, nested }) => {
                const tokens = usage[part];
                return tokens === undefined ? null : (
                    <div
                        key={part}
                        className="flex justify-between gap-6"
                    >
                        <dt
                            className={cn(nested && "pl-3 text-text-secondary")}
                        >
                            {t(label)}
                        </dt>
                        <dd className="tabular-nums">
                            {formatExactTokenCount(tokens)}
                        </dd>
                    </div>
                );
            })}
        </dl>
    );
}
