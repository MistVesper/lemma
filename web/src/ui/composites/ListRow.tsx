import type { ComponentProps, ReactNode } from "react";

import { ListRowContent } from "@/ui/primitives/list-row";

interface ListRowProps {
    leading?: ReactNode;
    title: ReactNode;
    description?: ReactNode;
    meta?: ReactNode;
    /** Buttons outside the row's own control, shown on hover or focus. */
    actions?: ReactNode;
    active?: boolean | undefined;
    /** Element of the row's own control, such as a button or a label. */
    render?: ComponentProps<typeof ListRowContent>["render"];
}

/**
 * Borderless list row: `leading`, `title` over `description`, and `meta` inside
 * the element `render` picks, then `actions` beside it. `active` marks the
 * current row.
 */
export function ListRow({
    leading,
    title,
    description,
    meta,
    actions,
    active,
    render,
}: ListRowProps) {
    return (
        <div
            data-slot="list-row"
            className="group/list-row flex w-full min-w-0 items-center rounded-md transition-colors duration-fast ease-enter hover:bg-hover has-disabled:hover:bg-transparent has-data-popup-open:bg-hover has-data-active:bg-selected has-[[data-slot=list-row-content]:active]:bg-selected has-[[data-slot=list-row-content]:focus-visible]:bg-hover motion-reduce:transition-none"
        >
            <ListRowContent
                active={active}
                render={render}
            >
                {leading !== undefined && (
                    <span className="flex shrink-0 items-center">
                        {leading}
                    </span>
                )}
                <span className="flex min-w-0 flex-1 flex-col">
                    <span className="truncate text-text">{title}</span>
                    {description !== undefined && (
                        <span className="truncate text-caption text-text-tertiary">
                            {description}
                        </span>
                    )}
                </span>
                {meta !== undefined && (
                    <span className="flex shrink-0 items-center gap-2 text-caption text-text-tertiary tabular-nums">
                        {meta}
                    </span>
                )}
            </ListRowContent>
            {actions !== undefined && (
                <div
                    data-slot="list-row-actions"
                    className="flex shrink-0 items-center gap-1 pr-1 opacity-0 transition-opacity duration-fast ease-enter group-hover/list-row:opacity-100 group-has-focus-visible/list-row:opacity-100 group-has-data-popup-open/list-row:opacity-100 motion-reduce:transition-none pointer-coarse:opacity-100 [&>button]:hover:bg-selected [&>button]:focus-visible:bg-selected"
                >
                    {actions}
                </div>
            )}
        </div>
    );
}
