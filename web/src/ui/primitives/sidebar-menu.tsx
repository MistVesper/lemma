import { mergeProps } from "@base-ui/react/merge-props";
import { useRender } from "@base-ui/react/use-render";
import { cva } from "class-variance-authority";
import type { VariantProps } from "class-variance-authority";
import * as React from "react";

import { cn } from "@/ui/lib/cn";
import { Kbd } from "@/ui/primitives/kbd";

function SidebarGroup({ className, ...props }: React.ComponentProps<"div">) {
    return (
        <div
            data-slot="sidebar-group"
            data-sidebar="group"
            className={cn(
                "relative flex w-full min-w-0 flex-col px-2 py-1.5",
                className,
            )}
            {...props}
        />
    );
}

function SidebarGroupLabel({
    className,
    render,
    ...props
}: useRender.ComponentProps<"div"> & React.ComponentProps<"div">) {
    return useRender({
        defaultTagName: "div",
        props: mergeProps<"div">(
            {
                className: cn(
                    "mt-1.5 flex h-6 shrink-0 items-center rounded-md px-2 text-caption font-medium text-text-tertiary focus-visible:outline-hidden contrast-more:focus-visible:outline-2 contrast-more:focus-visible:outline-offset-2 contrast-more:focus-visible:outline-text contrast-more:focus-visible:outline-solid [&>svg]:size-4 [&>svg]:shrink-0",
                    className,
                ),
            },
            props,
        ),
        render,
        state: { slot: "sidebar-group-label", sidebar: "group-label" },
    });
}

function SidebarGroupContent({
    className,
    ...props
}: React.ComponentProps<"div">) {
    return (
        <div
            data-slot="sidebar-group-content"
            data-sidebar="group-content"
            className={cn("w-full text-small", className)}
            {...props}
        />
    );
}

function SidebarMenu({ className, ...props }: React.ComponentProps<"ul">) {
    return (
        <ul
            data-slot="sidebar-menu"
            data-sidebar="menu"
            className={cn(
                "flex w-full min-w-0 flex-col gap-0.5 text-small",
                className,
            )}
            {...props}
        />
    );
}

function SidebarMenuItem({ className, ...props }: React.ComponentProps<"li">) {
    return (
        <li
            data-slot="sidebar-menu-item"
            data-sidebar="menu-item"
            className={cn("group/menu-item relative", className)}
            {...props}
        />
    );
}

const sidebarMenuButtonVariants = cva(
    "peer/menu-button group/menu-button flex w-full items-center gap-2 overflow-hidden rounded-lg px-2 text-left text-small text-text transition-[background-color,color] duration-fast ease-enter group-has-data-popup-open/menu-item:bg-hover group-has-data-[sidebar=menu-action]/menu-item:pr-8 hover:bg-hover focus-visible:bg-hover focus-visible:outline-hidden active:bg-selected disabled:pointer-events-none disabled:opacity-50 aria-disabled:pointer-events-none aria-disabled:opacity-50 data-popup-open:bg-hover contrast-more:focus-visible:outline-2 contrast-more:focus-visible:outline-offset-2 contrast-more:focus-visible:outline-text contrast-more:focus-visible:outline-solid data-active:bg-selected data-active:font-medium [&_svg]:size-4 [&_svg]:shrink-0 [&_svg]:text-text-secondary data-active:[&_svg]:text-text [&>span:last-child]:truncate",
    {
        variants: { size: { default: "h-8", sm: "h-7" } },
        defaultVariants: { size: "default" },
    },
);

/**
 * `isActive` marks the entry of the page on screen. `shortcut` shows a key
 * combination at the end on hover or keyboard focus, hidden from assistive
 * technology; name it in `aria-keyshortcuts` too.
 */
function SidebarMenuButton({
    render,
    isActive = false,
    shortcut,
    size = "default",
    className,
    children,
    ...props
}: useRender.ComponentProps<"button"> &
    React.ComponentProps<"button"> & {
        isActive?: boolean;
        shortcut?: string | undefined;
    } & VariantProps<typeof sidebarMenuButtonVariants>) {
    return useRender({
        defaultTagName: "button",
        props: mergeProps<"button">(
            {
                "aria-current": isActive ? "page" : undefined,
                className: cn(sidebarMenuButtonVariants({ size }), className),
                children: (
                    <>
                        {children}
                        {shortcut !== undefined && (
                            <span
                                aria-hidden="true"
                                className="ml-auto opacity-0 transition-opacity duration-fast ease-enter group-hover/menu-button:opacity-100 group-focus-visible/menu-button:opacity-100 motion-reduce:transition-none"
                            >
                                <Kbd>{shortcut}</Kbd>
                            </span>
                        )}
                    </>
                ),
            },
            props,
        ),
        render,
        state: {
            slot: "sidebar-menu-button",
            sidebar: "menu-button",
            size,
            active: isActive,
        },
    });
}

/**
 * Caption at the end of a `SidebarMenuButton`, shown on hover or focus of its
 * item.
 */
function SidebarMenuHint({
    className,
    ...props
}: React.ComponentProps<"span">) {
    return (
        <span
            data-slot="sidebar-menu-hint"
            className={cn(
                "hidden shrink-0 text-caption text-text-tertiary tabular-nums group-hover/menu-item:inline group-has-focus-visible/menu-item:inline pointer-coarse:inline",
                className,
            )}
            {...props}
        />
    );
}

function SidebarMenuAction({
    className,
    render,
    showOnHover = false,
    ...props
}: useRender.ComponentProps<"button"> &
    React.ComponentProps<"button"> & { showOnHover?: boolean }) {
    return useRender({
        defaultTagName: "button",
        props: mergeProps<"button">(
            {
                className: cn(
                    "absolute top-1.5 right-1 flex aspect-square w-5 items-center justify-center rounded-md p-0 text-text-secondary transition-colors peer-hover/menu-button:text-text peer-data-[size=default]/menu-button:top-1.5 peer-data-[size=sm]/menu-button:top-1 after:absolute after:-inset-2 hover:bg-hover hover:text-text focus-visible:bg-hover focus-visible:text-text focus-visible:outline-hidden active:bg-selected data-popup-open:text-text contrast-more:focus-visible:outline-2 contrast-more:focus-visible:outline-offset-2 contrast-more:focus-visible:outline-text contrast-more:focus-visible:outline-solid md:after:hidden [&>svg]:size-4 [&>svg]:shrink-0",
                    showOnHover &&
                        "group-hover/menu-item:opacity-100 group-has-focus-visible/menu-item:opacity-100 group-has-data-popup-open/menu-item:opacity-100 peer-data-active/menu-button:text-text md:opacity-0",
                    className,
                ),
            },
            props,
        ),
        render,
        state: { slot: "sidebar-menu-action", sidebar: "menu-action" },
    });
}

export {
    SidebarGroup,
    SidebarGroupContent,
    SidebarGroupLabel,
    SidebarMenu,
    SidebarMenuAction,
    SidebarMenuButton,
    SidebarMenuHint,
    SidebarMenuItem,
};
