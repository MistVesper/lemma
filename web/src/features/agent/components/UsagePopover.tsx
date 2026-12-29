import { useTranslation } from "react-i18next";

import type { Usage } from "@/gen/wire/Usage";
import { Button } from "@/ui/primitives/button";
import {
    Popover,
    PopoverContent,
    PopoverTrigger,
} from "@/ui/primitives/popover";

import { UsageBreakdown } from "./UsageBreakdown";

/** A muted button showing `label` that opens the token breakdown of `usage`. */
export function UsagePopover({
    label,
    usage,
}: {
    label: string;
    usage: Usage;
}) {
    const { t } = useTranslation();
    const title = t("session.usageTitle");

    return (
        <Popover>
            <PopoverTrigger
                render={
                    <Button
                        type="button"
                        variant="quiet"
                        size="xs"
                        className="max-w-full min-w-0 shrink"
                    />
                }
            >
                <span className="truncate">{label}</span>
            </PopoverTrigger>
            <PopoverContent
                align="start"
                aria-label={title}
            >
                <div className="flex min-w-52 flex-col gap-2 p-3 text-small">
                    <span className="font-medium">{title}</span>
                    <UsageBreakdown usage={usage} />
                </div>
            </PopoverContent>
        </Popover>
    );
}
