import {
    Tooltip,
    TooltipContent,
    TooltipTrigger,
} from "@/ui/primitives/tooltip";

interface ScrollOutlineItem {
    id: string;
    /** Accessible name of the tick. */
    name: string;
    /** Text the tooltip of the tick shows. */
    preview: string;
}

/**
 * Rail of ticks at the right edge of the nearest positioned ancestor, one per
 * item of a long scroll. Each tick takes 24px of height, and a rail taller than
 * its ancestor scrolls. Hidden on narrow windows.
 */
export function ScrollOutline({
    label,
    items,
    onSelect,
}: {
    label: string;
    items: readonly ScrollOutlineItem[];
    onSelect: (id: string) => void;
}) {
    return (
        <nav
            aria-label={label}
            data-slot="scroll-outline"
            className="pointer-events-none absolute top-1/2 right-3 z-20 no-scrollbar hidden max-h-[calc(100%-4rem)] -translate-y-1/2 flex-col items-end overflow-y-auto md:flex"
        >
            {items.map((item) => (
                <Tooltip key={item.id}>
                    <TooltipTrigger
                        render={
                            <button
                                type="button"
                                aria-label={item.name}
                                onClick={() => onSelect(item.id)}
                                className="group/tick pointer-events-auto flex h-6 w-8 shrink-0 cursor-pointer items-center justify-end rounded-sm focus-visible:outline-hidden contrast-more:focus-visible:outline-2 contrast-more:focus-visible:-outline-offset-2 contrast-more:focus-visible:outline-text contrast-more:focus-visible:outline-solid forced-colors:focus-visible:-outline-offset-2"
                            />
                        }
                    >
                        <span className="h-0.5 w-3 rounded-full bg-outline transition-width-color duration-fast ease-enter group-hover/tick:w-5 group-hover/tick:bg-text group-focus-visible/tick:w-5 group-focus-visible/tick:bg-text motion-reduce:transition-none forced-colors:bg-[CanvasText]" />
                    </TooltipTrigger>
                    <TooltipContent side="left">{item.preview}</TooltipContent>
                </Tooltip>
            ))}
        </nav>
    );
}
