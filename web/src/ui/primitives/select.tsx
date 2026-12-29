import { Select as SelectPrimitive } from "@base-ui/react/select";
import ChevronsUpDownIcon from "lucide-react/icons/chevrons-up-down";

import { cn } from "@/ui/lib/cn";
import { DrawnCheck } from "@/ui/primitives/drawn-check";
import {
    ScrollAreaRoot,
    ScrollAreaViewport,
} from "@/ui/primitives/scroll-area";

const Select = SelectPrimitive.Root;

function SelectValue({ className, ...props }: SelectPrimitive.Value.Props) {
    return (
        <SelectPrimitive.Value
            data-slot="select-value"
            className={cn("flex flex-1 text-left", className)}
            {...props}
        />
    );
}

function SelectTrigger({
    className,
    size = "default",
    children,
    ...props
}: SelectPrimitive.Trigger.Props & { size?: "sm" | "default" }) {
    return (
        <SelectPrimitive.Trigger
            data-slot="select-trigger"
            data-size={size}
            className={cn(
                "flex w-fit items-center justify-between gap-1.5 rounded-lg border border-transparent bg-fill pr-2 pl-2.5 text-body whitespace-nowrap transition-[background-color,color] duration-fast ease-enter select-none hover:bg-hover focus-visible:bg-hover focus-visible:outline-hidden active:bg-selected disabled:cursor-not-allowed disabled:bg-fill disabled:opacity-50 aria-invalid:border-danger data-placeholder:text-text-tertiary data-popup-open:bg-hover data-[size=default]:h-8 data-[size=sm]:h-7 *:data-[slot=select-value]:flex *:data-[slot=select-value]:items-center *:data-[slot=select-value]:gap-1.5 *:data-[slot=select-value]:overflow-hidden contrast-more:focus-visible:outline-2 contrast-more:focus-visible:outline-offset-2 contrast-more:focus-visible:outline-text contrast-more:focus-visible:outline-solid [&_svg]:pointer-events-none [&_svg]:shrink-0 [&_svg:not([class*='size-'])]:size-4",
                className,
            )}
            {...props}
        >
            {children}
            <SelectPrimitive.Icon render={<span className="inline-flex" />}>
                <ChevronsUpDownIcon className="pointer-events-none size-4 text-text-secondary" />
            </SelectPrimitive.Icon>
        </SelectPrimitive.Trigger>
    );
}

function SelectContent({
    className,
    children,
    side = "bottom",
    sideOffset = 4,
    align = "center",
    alignOffset = 0,
    alignItemWithTrigger = true,
    ...props
}: SelectPrimitive.Popup.Props &
    Pick<
        SelectPrimitive.Positioner.Props,
        "align" | "alignOffset" | "side" | "sideOffset" | "alignItemWithTrigger"
    >) {
    return (
        <SelectPrimitive.Portal>
            <SelectPrimitive.Positioner
                side={side}
                sideOffset={sideOffset}
                align={align}
                alignOffset={alignOffset}
                alignItemWithTrigger={alignItemWithTrigger}
                className="isolate z-50"
            >
                <SelectPrimitive.Popup
                    data-slot="select-content"
                    data-align-trigger={alignItemWithTrigger}
                    className={cn(
                        "relative z-50 flex max-h-(--available-height) w-(--anchor-width) min-w-36 origin-(--transform-origin) flex-col overflow-hidden rounded-lg border border-outline bg-surface-high text-text shadow-overlay transition-[opacity,scale] duration-fast ease-enter data-ending-style:scale-98 data-ending-style:opacity-0 data-ending-style:duration-quick data-instant:transition-none data-starting-style:scale-98 data-starting-style:opacity-0 data-[align-trigger=true]:transition-none data-[side=none]:transition-none motion-reduce:transition-none",
                        className,
                    )}
                    {...props}
                >
                    <ScrollAreaRoot>
                        <SelectPrimitive.List
                            render={
                                <ScrollAreaViewport
                                    fade
                                    tabIndex={-1}
                                    className="overflow-scroll!"
                                />
                            }
                        >
                            <div
                                role="presentation"
                                className="p-1"
                            >
                                {children}
                            </div>
                        </SelectPrimitive.List>
                    </ScrollAreaRoot>
                </SelectPrimitive.Popup>
            </SelectPrimitive.Positioner>
        </SelectPrimitive.Portal>
    );
}

function SelectItem({
    className,
    children,
    ...props
}: SelectPrimitive.Item.Props) {
    return (
        <SelectPrimitive.Item
            data-slot="select-item"
            className={cn(
                "relative flex h-8 w-full cursor-default items-center gap-1.5 rounded-md pr-8 pl-2 text-body outline-none select-none data-highlighted:bg-hover data-highlighted:outline-hidden contrast-more:data-highlighted:outline-2 contrast-more:data-highlighted:-outline-offset-2 contrast-more:data-highlighted:outline-text contrast-more:data-highlighted:outline-solid forced-colors:data-highlighted:-outline-offset-2 data-disabled:pointer-events-none data-disabled:opacity-50 [&_svg]:pointer-events-none [&_svg]:shrink-0 [&_svg:not([class*='size-'])]:size-4 *:[span]:last:flex *:[span]:last:items-center *:[span]:last:gap-2",
                className,
            )}
            {...props}
        >
            <SelectPrimitive.ItemText className="flex flex-1 shrink-0 gap-2 whitespace-nowrap">
                {children}
            </SelectPrimitive.ItemText>
            <SelectPrimitive.ItemIndicator
                render={
                    <span className="pointer-events-none absolute right-2 flex size-4 items-center justify-center" />
                }
            >
                <DrawnCheck className="pointer-events-none" />
            </SelectPrimitive.ItemIndicator>
        </SelectPrimitive.Item>
    );
}

export { Select, SelectContent, SelectItem, SelectTrigger, SelectValue };
