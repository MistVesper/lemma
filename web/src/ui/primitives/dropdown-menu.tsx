import { Menu as MenuPrimitive } from "@base-ui/react/menu";

import { cn } from "@/ui/lib/cn";
import { DrawnCheck } from "@/ui/primitives/drawn-check";

function DropdownMenu({ ...props }: MenuPrimitive.Root.Props) {
    return (
        <MenuPrimitive.Root
            data-slot="dropdown-menu"
            {...props}
        />
    );
}

function DropdownMenuTrigger({ ...props }: MenuPrimitive.Trigger.Props) {
    return (
        <MenuPrimitive.Trigger
            data-slot="dropdown-menu-trigger"
            {...props}
        />
    );
}

function DropdownMenuContent({
    align = "start",
    alignOffset = 0,
    side = "bottom",
    sideOffset = 4,
    className,
    ...props
}: MenuPrimitive.Popup.Props &
    Pick<
        MenuPrimitive.Positioner.Props,
        "align" | "alignOffset" | "side" | "sideOffset"
    >) {
    return (
        <MenuPrimitive.Portal>
            <MenuPrimitive.Positioner
                className="isolate z-50 outline-none"
                align={align}
                alignOffset={alignOffset}
                side={side}
                sideOffset={sideOffset}
            >
                <MenuPrimitive.Popup
                    data-slot="dropdown-menu-content"
                    className={cn(
                        "relative z-50 max-h-(--available-height) w-(--anchor-width) min-w-32 origin-(--transform-origin) overflow-x-hidden overflow-y-auto rounded-lg border border-outline bg-surface-high p-1 text-text shadow-overlay transition-[opacity,scale] duration-fast ease-enter outline-none data-ending-style:scale-98 data-ending-style:opacity-0 data-ending-style:duration-quick data-instant:transition-none data-starting-style:scale-98 data-starting-style:opacity-0 data-[side=none]:transition-none motion-reduce:transition-none",
                        className,
                    )}
                    {...props}
                />
            </MenuPrimitive.Positioner>
        </MenuPrimitive.Portal>
    );
}

function DropdownMenuGroup({ ...props }: MenuPrimitive.Group.Props) {
    return (
        <MenuPrimitive.Group
            data-slot="dropdown-menu-group"
            {...props}
        />
    );
}

function DropdownMenuLabel({
    className,
    ...props
}: MenuPrimitive.GroupLabel.Props) {
    return (
        <MenuPrimitive.GroupLabel
            data-slot="dropdown-menu-label"
            className={cn(
                "px-2 pt-1.5 pb-1 text-caption font-medium text-text-tertiary",
                className,
            )}
            {...props}
        />
    );
}

function DropdownMenuItem({
    className,
    variant = "default",
    ...props
}: MenuPrimitive.Item.Props & { variant?: "default" | "destructive" }) {
    return (
        <MenuPrimitive.Item
            data-slot="dropdown-menu-item"
            data-variant={variant}
            className={cn(
                "group/dropdown-menu-item relative flex h-8 cursor-default items-center gap-1.5 rounded-md px-2 text-body outline-none select-none data-highlighted:bg-hover data-highlighted:outline-hidden data-[variant=destructive]:text-danger contrast-more:data-highlighted:outline-2 contrast-more:data-highlighted:-outline-offset-2 contrast-more:data-highlighted:outline-text contrast-more:data-highlighted:outline-solid data-disabled:pointer-events-none data-disabled:opacity-50 [&_svg]:pointer-events-none [&_svg]:shrink-0 [&_svg:not([class*='size-'])]:size-4 data-[variant=destructive]:*:[svg]:text-danger",
                className,
            )}
            {...props}
        />
    );
}

const CHOICE_ITEM_CLASS =
    "relative flex h-8 cursor-default items-center gap-1.5 rounded-md pr-8 pl-2 text-body select-none outline-none data-highlighted:outline-hidden contrast-more:data-highlighted:outline-2 contrast-more:data-highlighted:outline-solid contrast-more:data-highlighted:-outline-offset-2 contrast-more:data-highlighted:outline-text data-highlighted:bg-hover data-disabled:pointer-events-none data-disabled:opacity-50 [&_svg]:pointer-events-none [&_svg]:shrink-0 [&_svg:not([class*='size-'])]:size-4";

function DropdownMenuCheckboxItem({
    className,
    children,
    ...props
}: MenuPrimitive.CheckboxItem.Props) {
    return (
        <MenuPrimitive.CheckboxItem
            data-slot="dropdown-menu-checkbox-item"
            className={cn(CHOICE_ITEM_CLASS, className)}
            {...props}
        >
            <span
                aria-hidden="true"
                className="pointer-events-none absolute right-2 flex items-center justify-center"
            >
                <MenuPrimitive.CheckboxItemIndicator>
                    <DrawnCheck />
                </MenuPrimitive.CheckboxItemIndicator>
            </span>
            {children}
        </MenuPrimitive.CheckboxItem>
    );
}

function DropdownMenuRadioGroup({ ...props }: MenuPrimitive.RadioGroup.Props) {
    return (
        <MenuPrimitive.RadioGroup
            data-slot="dropdown-menu-radio-group"
            {...props}
        />
    );
}

function DropdownMenuRadioItem({
    className,
    children,
    ...props
}: MenuPrimitive.RadioItem.Props) {
    return (
        <MenuPrimitive.RadioItem
            data-slot="dropdown-menu-radio-item"
            className={cn(CHOICE_ITEM_CLASS, className)}
            {...props}
        >
            <span
                aria-hidden="true"
                className="pointer-events-none absolute right-2 flex items-center justify-center"
            >
                <MenuPrimitive.RadioItemIndicator>
                    <DrawnCheck />
                </MenuPrimitive.RadioItemIndicator>
            </span>
            {children}
        </MenuPrimitive.RadioItem>
    );
}

function DropdownMenuSeparator({
    className,
    ...props
}: MenuPrimitive.Separator.Props) {
    return (
        <MenuPrimitive.Separator
            data-slot="dropdown-menu-separator"
            className={cn("-mx-1 my-1 h-px bg-border", className)}
            {...props}
        />
    );
}

export {
    DropdownMenu,
    DropdownMenuTrigger,
    DropdownMenuContent,
    DropdownMenuGroup,
    DropdownMenuLabel,
    DropdownMenuItem,
    DropdownMenuCheckboxItem,
    DropdownMenuRadioGroup,
    DropdownMenuRadioItem,
    DropdownMenuSeparator,
};
