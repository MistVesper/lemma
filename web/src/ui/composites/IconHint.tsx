import type { ReactNode } from "react";

import {
    Tooltip,
    TooltipContent,
    TooltipTrigger,
} from "@/ui/primitives/tooltip";

/**
 * An informative icon named by `label`, which a tooltip shows on hover and
 * keyboard focus.
 */
export function IconHint({
    label,
    children,
}: {
    label: string;
    children: ReactNode;
}) {
    return (
        <Tooltip>
            <TooltipTrigger
                tabIndex={0}
                render={
                    <span
                        role="img"
                        aria-label={label}
                        data-slot="icon-hint"
                        className="inline-flex rounded-sm transition-colors duration-fast ease-enter focus-visible:bg-hover focus-visible:text-text focus-visible:outline-hidden motion-reduce:transition-none contrast-more:focus-visible:outline-2 contrast-more:focus-visible:outline-offset-2 contrast-more:focus-visible:outline-text contrast-more:focus-visible:outline-solid"
                    />
                }
            >
                {children}
            </TooltipTrigger>
            <TooltipContent>{label}</TooltipContent>
        </Tooltip>
    );
}
