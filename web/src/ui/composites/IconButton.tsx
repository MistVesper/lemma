import type { ComponentProps, ReactNode } from "react";

import { Button } from "@/ui/primitives/button";
import {
    Tooltip,
    TooltipContent,
    TooltipTrigger,
} from "@/ui/primitives/tooltip";

type IconButtonProps = Pick<
    ComponentProps<typeof Button>,
    "variant" | "tone" | "shape" | "disabled" | "loading" | "onClick"
> & { label: string; size?: "xs" | "sm" | undefined; children: ReactNode };

/**
 * Icon-only button whose `label` is both its accessible name and its tooltip.
 * It passes on the props a popup trigger adds when it is the trigger's
 * `render`.
 */
export function IconButton({
    label,
    size = "sm",
    variant = "ghost",
    children,
    ...props
}: IconButtonProps) {
    return (
        <Tooltip>
            <TooltipTrigger
                render={
                    <Button
                        type="button"
                        variant={variant}
                        size={size === "xs" ? "icon-xs" : "icon-sm"}
                        aria-label={label}
                        {...props}
                    />
                }
            >
                {children}
            </TooltipTrigger>
            <TooltipContent>{label}</TooltipContent>
        </Tooltip>
    );
}
