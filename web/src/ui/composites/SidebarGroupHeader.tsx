import ChevronRightIcon from "lucide-react/icons/chevron-right";
import type { ReactNode } from "react";

import { cn } from "@/ui/lib/cn";
import {
    Collapsible,
    CollapsibleContent,
    CollapsibleTrigger,
} from "@/ui/primitives/collapsible";
import { SidebarMenuAction } from "@/ui/primitives/sidebar-menu";
import {
    Tooltip,
    TooltipContent,
    TooltipTrigger,
} from "@/ui/primitives/tooltip";

interface SidebarGroupAction {
    label: string;
    icon: ReactNode;
    onClick: () => void;
}

/**
 * Header of a sidebar group that collapses the entries in `children`. `active`
 * marks the group the page on screen belongs to, and `action` adds an icon
 * button at the end, shown on hover or keyboard focus.
 */
export function SidebarGroupHeader({
    label,
    tooltip,
    active,
    action,
    open,
    onOpenChange,
    children,
}: {
    label: string;
    tooltip: string | undefined;
    active: boolean;
    action: SidebarGroupAction | undefined;
    open: boolean;
    onOpenChange: (open: boolean) => void;
    children: ReactNode;
}) {
    const trigger = (
        <CollapsibleTrigger className="group/disclosure flex h-7 w-full min-w-0 cursor-pointer items-center gap-1 rounded-lg px-2 text-left text-caption text-text-secondary transition-colors duration-fast ease-enter group-has-data-[sidebar=menu-action]/menu-item:pr-8 hover:bg-hover hover:text-text focus-visible:bg-hover focus-visible:text-text focus-visible:outline-hidden active:bg-selected motion-reduce:transition-none contrast-more:focus-visible:outline-2 contrast-more:focus-visible:-outline-offset-2 contrast-more:focus-visible:outline-text contrast-more:focus-visible:outline-solid forced-colors:focus-visible:-outline-offset-2">
            <ChevronRightIcon
                aria-hidden="true"
                className="size-3.5 shrink-0 transition-transform duration-fast ease-enter group-data-panel-open/disclosure:rotate-90 motion-reduce:transition-none"
            />
            <span
                aria-current={active ? "true" : undefined}
                className={cn(
                    "min-w-0 truncate",
                    active && "font-medium text-text",
                )}
            >
                {label}
            </span>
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
                {action !== undefined && (
                    <Tooltip>
                        <TooltipTrigger
                            render={
                                <SidebarMenuAction
                                    type="button"
                                    showOnHover
                                    aria-label={action.label}
                                    className="top-1 [&>svg]:size-3.5"
                                    onClick={action.onClick}
                                />
                            }
                        >
                            {action.icon}
                        </TooltipTrigger>
                        <TooltipContent>{action.label}</TooltipContent>
                    </Tooltip>
                )}
            </div>
            <CollapsibleContent>{children}</CollapsibleContent>
        </Collapsible>
    );
}
