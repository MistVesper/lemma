import { Popover as PopoverPrimitive } from "@base-ui/react/popover";

import { cn } from "@/ui/lib/cn";

const Popover = PopoverPrimitive.Root;

function PopoverTrigger({ ...props }: PopoverPrimitive.Trigger.Props) {
    return (
        <PopoverPrimitive.Trigger
            data-slot="popover-trigger"
            {...props}
        />
    );
}

/** The heading that names an open popover. */
function PopoverTitle({ className, ...props }: PopoverPrimitive.Title.Props) {
    return (
        <PopoverPrimitive.Title
            data-slot="popover-title"
            className={cn("text-body font-medium", className)}
            {...props}
        />
    );
}

function PopoverContent({
    className,
    align = "center",
    side = "bottom",
    sideOffset = 4,
    ...props
}: PopoverPrimitive.Popup.Props &
    Pick<PopoverPrimitive.Positioner.Props, "align" | "side" | "sideOffset">) {
    return (
        <PopoverPrimitive.Portal>
            <PopoverPrimitive.Positioner
                align={align}
                side={side}
                sideOffset={sideOffset}
                className="isolate z-50 outline-none"
            >
                <PopoverPrimitive.Popup
                    data-slot="popover-content"
                    className={cn(
                        "origin-(--transform-origin) rounded-lg border border-outline bg-surface-high text-text shadow-overlay transition-[opacity,scale] duration-fast ease-enter outline-none data-ending-style:scale-98 data-ending-style:opacity-0 data-ending-style:duration-quick data-instant:transition-none data-starting-style:scale-98 data-starting-style:opacity-0 data-[side=none]:transition-none motion-reduce:transition-none",
                        className,
                    )}
                    {...props}
                />
            </PopoverPrimitive.Positioner>
        </PopoverPrimitive.Portal>
    );
}

export { Popover, PopoverContent, PopoverTitle, PopoverTrigger };
