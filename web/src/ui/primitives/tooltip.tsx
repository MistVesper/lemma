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
    collisionPadding = 5,
    ...props
}: TooltipPrimitive.Provider.Props & { collisionPadding?: CollisionPadding }) {
    return (
        <CollisionPaddingContext value={collisionPadding}>
            <TooltipPrimitive.Provider
                data-slot="tooltip-provider"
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
                        "z-50 inline-flex w-fit max-w-xs origin-(--transform-origin) items-center gap-1.5 rounded-md border border-outline bg-surface-high px-2 py-1 text-caption text-text shadow-overlay transition-[opacity,scale] duration-fast ease-enter has-data-[slot=kbd]:pr-1.5 data-ending-style:scale-98 data-ending-style:opacity-0 data-ending-style:duration-quick data-instant:transition-none data-starting-style:scale-98 data-starting-style:opacity-0 data-[side=none]:transition-none **:data-[slot=kbd]:relative **:data-[slot=kbd]:isolate **:data-[slot=kbd]:z-50 **:data-[slot=kbd]:rounded-sm motion-reduce:transition-none",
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
