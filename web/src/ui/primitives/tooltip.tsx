import { Tooltip as TooltipPrimitive } from "@base-ui/react/tooltip";
import * as React from "react";

import { cn } from "@/ui/lib/cn";

type CollisionPadding = NonNullable<
    TooltipPrimitive.Positioner.Props["collisionPadding"]
>;

const CollisionPaddingContext = React.createContext<CollisionPadding>(5);

/**
 * `collisionPadding` sets the viewport inset every tooltip below keeps, such as
 * room for a titlebar.
 */
function TooltipProvider({
    delay = 0,
    collisionPadding = 5,
    ...props
}: TooltipPrimitive.Provider.Props & { collisionPadding?: CollisionPadding }) {
    return (
        <CollisionPaddingContext value={collisionPadding}>
            <TooltipPrimitive.Provider
                data-slot="tooltip-provider"
                delay={delay}
                {...props}
            />
        </CollisionPaddingContext>
    );
}

function Tooltip({ ...props }: TooltipPrimitive.Root.Props) {
    return (
        <TooltipPrimitive.Root
            data-slot="tooltip"
            {...props}
        />
    );
}

function TooltipTrigger({ ...props }: TooltipPrimitive.Trigger.Props) {
    return (
        <TooltipPrimitive.Trigger
            data-slot="tooltip-trigger"
            {...props}
        />
    );
}

function TooltipContent({
    className,
    side = "top",
    sideOffset = 4,
    align = "center",
    alignOffset = 0,
    collisionPadding,
    children,
    ...props
}: TooltipPrimitive.Popup.Props &
    Pick<
        TooltipPrimitive.Positioner.Props,
        "align" | "alignOffset" | "collisionPadding" | "side" | "sideOffset"
    >) {
    const providerPadding = React.use(CollisionPaddingContext);
    return (
        <TooltipPrimitive.Portal>
            <TooltipPrimitive.Positioner
                align={align}
                alignOffset={alignOffset}
                side={side}
                sideOffset={sideOffset}
                collisionPadding={collisionPadding ?? providerPadding}
                className="isolate z-50"
            >
                <TooltipPrimitive.Popup
                    data-slot="tooltip-content"
                    className={cn(
                        "z-50 inline-flex w-fit max-w-xs origin-(--transform-origin) items-center gap-1.5 rounded-md border border-outline bg-surface-high px-2 py-1 text-caption text-text shadow-overlay duration-fast ease-enter has-data-[slot=kbd]:pr-1.5 data-[side=bottom]:slide-in-from-top-2 data-[side=inline-end]:slide-in-from-left-2 data-[side=inline-start]:slide-in-from-right-2 data-[side=left]:slide-in-from-right-2 data-[side=right]:slide-in-from-left-2 data-[side=top]:slide-in-from-bottom-2 **:data-[slot=kbd]:relative **:data-[slot=kbd]:isolate **:data-[slot=kbd]:z-50 **:data-[slot=kbd]:rounded-sm data-open:animate-in data-open:fade-in-0 data-open:zoom-in-95 data-closed:animate-out data-closed:duration-fast data-closed:ease-exit data-closed:fade-out-0 data-closed:zoom-out-95",
                        className,
                    )}
                    {...props}
                >
                    {children}
                </TooltipPrimitive.Popup>
            </TooltipPrimitive.Positioner>
        </TooltipPrimitive.Portal>
    );
}

export { Tooltip, TooltipContent, TooltipProvider, TooltipTrigger };
