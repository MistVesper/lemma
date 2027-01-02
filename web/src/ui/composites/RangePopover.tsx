import type { ReactNode } from "react";

import { Button } from "@/ui/primitives/button";
import {
    Popover,
    PopoverContent,
    PopoverTitle,
    PopoverTrigger,
} from "@/ui/primitives/popover";

interface RangePopoverProps {
    title: string;
    /** Short form of the range on the button, such as `0–2`. */
    summary: string;
    children: ReactNode;
}

/** Compact outlined button showing a range, which opens the fields editing it. */
export function RangePopover({ title, summary, children }: RangePopoverProps) {
    return (
        <Popover>
            <PopoverTrigger
                render={
                    <Button
                        type="button"
                        variant="ghost"
                        aria-label={`${title} ${summary}`}
                        className="rounded-lg border-outline px-2 font-mono text-small font-normal text-text-secondary tabular-nums"
                    />
                }
            >
                {summary}
            </PopoverTrigger>
            <PopoverContent
                align="end"
                className="flex w-56 flex-col gap-2 p-3"
            >
                <PopoverTitle>{title}</PopoverTitle>
                {children}
            </PopoverContent>
        </Popover>
    );
}
