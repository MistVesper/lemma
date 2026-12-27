import type { ReactNode } from "react";

import { cn } from "@/ui/lib/cn";
import { SidebarMenuAction } from "@/ui/primitives/sidebar-menu";
import {
    Tooltip,
    TooltipContent,
    TooltipTrigger,
} from "@/ui/primitives/tooltip";

import { Disclosure } from "./Disclosure";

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
    return (
        <Disclosure
            variant="sidebar"
            label={
                <span
                    aria-current={active ? "true" : undefined}
                    className={cn(active && "font-medium text-text")}
                >
                    {label}
                </span>
            }
            tooltip={tooltip}
            open={open}
            onOpenChange={onOpenChange}
            action={
                action === undefined ? undefined : (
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
                )
            }
        >
            {children}
        </Disclosure>
    );
}
