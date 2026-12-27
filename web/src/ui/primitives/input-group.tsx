import { cva } from "class-variance-authority";
import type { VariantProps } from "class-variance-authority";
import * as React from "react";

import { cn } from "@/ui/lib/cn";
import { Button } from "@/ui/primitives/button";
import { Input } from "@/ui/primitives/input";

function InputGroup({ className, ...props }: React.ComponentProps<"div">) {
    return (
        <div
            data-slot="input-group"
            role="group"
            className={cn(
                "group/input-group relative flex h-8 w-full min-w-0 items-center rounded-lg border border-transparent bg-fill transition-colors has-[[data-slot=input-group-control]:disabled]:opacity-50 has-[[data-slot=input-group-control]:focus]:bg-hover has-[[data-slot=input-group-control]:focus-visible]:outline-hidden has-[[data-slot=input-group-control]:hover]:bg-hover has-[[data-slot][aria-invalid=true]]:border-danger has-[>textarea]:h-auto contrast-more:has-[[data-slot=input-group-control]:focus-visible]:outline-2 contrast-more:has-[[data-slot=input-group-control]:focus-visible]:outline-offset-2 contrast-more:has-[[data-slot=input-group-control]:focus-visible]:outline-text contrast-more:has-[[data-slot=input-group-control]:focus-visible]:outline-solid has-[>[data-align=inline-end]]:[&>input]:pr-1.5 has-[>[data-align=inline-start]]:[&>input]:pl-1.5",
                className,
            )}
            {...props}
        />
    );
}

const inputGroupAddonVariants = cva(
    "flex h-auto cursor-text items-center justify-center gap-2 py-1.5 text-body font-medium text-text-secondary select-none group-data-[disabled=true]/input-group:opacity-50 [&>kbd]:rounded-sm [&>svg:not([class*='size-'])]:size-4",
    {
        variants: {
            align: {
                "inline-start":
                    "order-first pl-2 has-[>button]:ml-[-0.3rem] has-[>kbd]:ml-[-0.15rem]",
                "inline-end":
                    "order-last pr-2 has-[>button]:mr-[-0.3rem] has-[>kbd]:mr-[-0.15rem]",
            },
        },
        defaultVariants: { align: "inline-start" },
    },
);

function InputGroupAddon({
    className,
    align = "inline-start",
    ...props
}: React.ComponentProps<"div"> & VariantProps<typeof inputGroupAddonVariants>) {
    return (
        // oxlint-disable-next-line jsx-a11y/click-events-have-key-events, jsx-a11y/no-noninteractive-element-interactions -- pointer shortcut to the control, which keyboard users reach with Tab
        <div
            role="group"
            data-slot="input-group-addon"
            data-align={align}
            className={cn(inputGroupAddonVariants({ align }), className)}
            onClick={(event) => {
                if (
                    event.target instanceof Element &&
                    event.target.closest("button") !== null
                ) {
                    return;
                }
                event.currentTarget.parentElement
                    ?.querySelector<HTMLElement>(
                        "[data-slot=input-group-control]",
                    )
                    ?.focus();
            }}
            {...props}
        />
    );
}

const inputGroupButtonVariants = cva(
    "flex items-center gap-2 text-body shadow-none",
    {
        variants: {
            size: {
                xs: "h-6 gap-1 rounded-sm px-1.5 [&>svg:not([class*='size-'])]:size-3.5",
                "icon-xs": "size-6 rounded-sm p-0 has-[>svg]:p-0",
            },
        },
        defaultVariants: { size: "xs" },
    },
);

function InputGroupButton({
    className,
    type = "button",
    variant = "ghost",
    size = "xs",
    ...props
}: Omit<React.ComponentProps<typeof Button>, "size" | "type"> &
    VariantProps<typeof inputGroupButtonVariants> & {
        type?: "button" | "submit" | "reset";
    }) {
    return (
        <Button
            type={type}
            data-size={size}
            variant={variant}
            className={cn(inputGroupButtonVariants({ size }), className)}
            {...props}
        />
    );
}

function InputGroupInput({
    className,
    ...props
}: React.ComponentProps<typeof Input>) {
    return (
        <Input
            data-slot="input-group-control"
            className={cn(
                "flex-1 rounded-none border-0 bg-transparent shadow-none hover:bg-transparent focus:bg-transparent focus-visible:outline-none contrast-more:focus-visible:outline-none",
                className,
            )}
            {...props}
        />
    );
}

export { InputGroup, InputGroupAddon, InputGroupButton, InputGroupInput };
