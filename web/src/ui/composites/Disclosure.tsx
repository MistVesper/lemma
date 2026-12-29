import ChevronRightIcon from "lucide-react/icons/chevron-right";
import type { ReactNode } from "react";

import { cn } from "@/ui/lib/cn";
import {
    Collapsible,
    CollapsibleContent,
    CollapsibleTrigger,
} from "@/ui/primitives/collapsible";
import {
    Tooltip,
    TooltipContent,
    TooltipTrigger,
} from "@/ui/primitives/tooltip";

/**
 * A quiet one-line trigger, `label` with `meta` after it and an `action` button
 * beside it, that reveals `children` below. Collapsed children leave the page.
 * The `sidebar` variant spans the width of a sidebar group.
 */
export function Disclosure({
    variant = "default",
    label,
    meta,
    tooltip,
    action,
    open,
    onOpenChange,
    children,
}: {
    variant?: "default" | "sidebar" | undefined;
    label: ReactNode;
    meta?: ReactNode;
    /** Completes the label on hover and focus of the trigger. */
    tooltip?: ReactNode;
    action?: ReactNode;
    open: boolean;
    onOpenChange: (open: boolean) => void;
    children: ReactNode;
}) {
    const trigger = (
        <CollapsibleTrigger
            className={cn(
                "group/disclosure min-w-0 cursor-pointer items-center text-left text-text-secondary transition-colors duration-fast ease-enter hover:bg-hover hover:text-text focus-visible:bg-hover focus-visible:text-text focus-visible:outline-hidden active:bg-selected motion-reduce:transition-none contrast-more:focus-visible:outline-2 contrast-more:focus-visible:-outline-offset-2 contrast-more:focus-visible:outline-text contrast-more:focus-visible:outline-solid forced-colors:focus-visible:-outline-offset-2",
                variant === "sidebar"
                    ? "flex h-7 w-full gap-1 rounded-lg px-2 text-caption group-has-data-[sidebar=menu-action]/menu-item:pr-8"
                    : "-ml-1.5 inline-flex min-h-7 max-w-full gap-2 rounded-md px-1.5 text-small",
            )}
        >
            <ChevronRightIcon
                aria-hidden="true"
                className="size-3.5 shrink-0 transition-transform duration-fast ease-enter group-data-panel-open/disclosure:rotate-90 motion-reduce:transition-none"
            />
            <span className="min-w-0 truncate">{label}</span>
            {meta !== undefined && (
                <span className="flex shrink-0 items-center gap-2 text-caption text-text-tertiary tabular-nums">
                    {meta}
                </span>
            )}
        </CollapsibleTrigger>
    );

    return (
        <Collapsible
            open={open}
            onOpenChange={(next) => onOpenChange(next)}
        >
            <div className="group/menu-item relative flex min-w-0 items-center gap-1">
                {tooltip === undefined ? (
                    trigger
                ) : (
                    <Tooltip>
                        <TooltipTrigger render={trigger} />
                        <TooltipContent side="right">{tooltip}</TooltipContent>
                    </Tooltip>
                )}
                {action}
            </div>
            <CollapsibleContent
                className={cn(variant === "default" && "-mx-1")}
            >
                <div
                    className={cn(variant === "default" && "px-1 pt-1 pb-0.5")}
                >
                    {children}
                </div>
            </CollapsibleContent>
        </Collapsible>
    );
}
