import type { ReactNode } from "react";

import { cn } from "@/ui/lib/cn";
import { ScrollArea } from "@/ui/primitives/scroll-area";

const COLUMNS =
    "grid grid-cols-[minmax(0,1fr)_1.75rem] items-center gap-x-3.5 gap-y-2 pr-4 pl-6 sm:grid-cols-[minmax(0,1fr)_12.5rem_1.75rem]";

interface PaneTableProps {
    label: string;
    valueLabel: string;
    /** Button at the end of the header. */
    action: ReactNode;
    children: ReactNode;
}

/**
 * Fills a pane with a header band above scrolling `PaneTableRow`s: details, a
 * 200px value control, and a row action. Narrow windows stack the value below
 * the details.
 */
export function PaneTable({
    label,
    valueLabel,
    action,
    children,
}: PaneTableProps) {
    return (
        <div
            data-slot="pane-table"
            className="grid h-full min-h-0 grid-rows-[auto_minmax(0,1fr)]"
        >
            <div className="flex items-center gap-3.5 border-b border-border py-2 pr-4 pl-6 text-small text-text-secondary sm:grid sm:grid-cols-[minmax(0,1fr)_15.125rem]">
                <span>{label}</span>
                <span className="flex flex-1 items-center justify-between gap-2">
                    <span className="max-sm:invisible">{valueLabel}</span>
                    {action}
                </span>
            </div>
            <ScrollArea fade>
                <div className="py-1.5">{children}</div>
            </ScrollArea>
        </div>
    );
}

interface PaneTableRowProps {
    /** Accessible name of the row, which its controls belong to. */
    label: string;
    details: ReactNode;
    value: ReactNode;
    action: ReactNode;
    /** Scrolls the row into view and fades it in. */
    entering: boolean;
}

/** One row of a `PaneTable`. */
export function PaneTableRow({
    label,
    details,
    value,
    action,
    entering,
}: PaneTableRowProps) {
    return (
        <div
            ref={entering ? revealRow : undefined}
            role="group"
            aria-label={label}
            data-slot="pane-table-row"
            className={cn(COLUMNS, "py-3", entering && "animate-tab-enter")}
        >
            <div className="min-w-0">{details}</div>
            <div className="min-w-0 max-sm:col-span-2 max-sm:row-start-2">
                {value}
            </div>
            {action}
        </div>
    );
}

/**
 * A row that has left its `PaneTable`: it collapses without taking focus or
 * input, then calls `onExited`. Reduced motion hides it at once.
 */
export function PaneTableExit({
    onExited,
    children,
}: {
    onExited: () => void;
    children: ReactNode;
}) {
    return (
        <div
            inert
            aria-hidden="true"
            data-slot="pane-table-exit"
            onTransitionEnd={(event) => {
                if (event.target === event.currentTarget) {
                    onExited();
                }
            }}
            className="grid grid-rows-[0fr] opacity-0 transition-[grid-template-rows,opacity] duration-base ease-enter motion-reduce:transition-none starting:grid-rows-[1fr] starting:opacity-100"
        >
            <div className="min-h-0 overflow-hidden">{children}</div>
        </div>
    );
}

function revealRow(row: HTMLElement | null) {
    row?.scrollIntoView({ block: "nearest" });
}
