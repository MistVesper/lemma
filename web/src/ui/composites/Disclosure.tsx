import ChevronRightIcon from "lucide-react/icons/chevron-right";
import type { ReactNode } from "react";

import {
    Collapsible,
    CollapsibleContent,
    CollapsibleTrigger,
} from "@/ui/primitives/collapsible";

/**
 * A quiet one-line trigger, `label` with `meta` after it and an `action` button
 * beside it, that reveals `children` below. Collapsed children leave the page.
 */
export function Disclosure({
    label,
    meta,
    action,
    open,
    onOpenChange,
    children,
}: {
    label: ReactNode;
    meta?: ReactNode;
    action?: ReactNode;
    open: boolean;
    onOpenChange: (open: boolean) => void;
    children: ReactNode;
}) {
    return (
        <Collapsible
            open={open}
            onOpenChange={(next) => onOpenChange(next)}
        >
            <div className="flex min-w-0 items-center gap-1">
                <CollapsibleTrigger className="group/disclosure -ml-1.5 inline-flex min-h-7 max-w-full min-w-0 cursor-pointer items-center gap-2 rounded-md px-1.5 text-left text-small text-text-secondary transition-colors duration-fast ease-enter hover:bg-hover hover:text-text focus-visible:bg-hover focus-visible:text-text focus-visible:outline-hidden active:bg-selected motion-reduce:transition-none contrast-more:focus-visible:outline-2 contrast-more:focus-visible:-outline-offset-2 contrast-more:focus-visible:outline-text contrast-more:focus-visible:outline-solid forced-colors:focus-visible:-outline-offset-2">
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
                {action}
            </div>
            <CollapsibleContent className="-mx-1">
                <div className="px-1 pt-1 pb-0.5">{children}</div>
            </CollapsibleContent>
        </Collapsible>
    );
}
