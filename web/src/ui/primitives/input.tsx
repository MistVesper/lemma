import { Input as InputPrimitive } from "@base-ui/react/input";
import { cva } from "class-variance-authority";
import type { VariantProps } from "class-variance-authority";
import * as React from "react";

import { cn } from "@/ui/lib/cn";

const inputVariants = cva(
    "w-full min-w-0 border border-transparent bg-fill text-text transition-colors file:inline-flex file:h-6 file:border-0 file:bg-transparent file:text-body file:font-medium file:text-text placeholder:text-text-tertiary hover:bg-hover focus:bg-hover focus-visible:outline-hidden disabled:pointer-events-none disabled:cursor-not-allowed disabled:opacity-50 aria-invalid:border-danger contrast-more:focus-visible:outline-2 contrast-more:focus-visible:outline-offset-2 contrast-more:focus-visible:outline-text contrast-more:focus-visible:outline-solid",
    {
        variants: {
            size: {
                default: "h-8 rounded-lg px-2.5 py-1 text-body",
                xs: "h-6 rounded-sm px-1.5 text-caption",
            },
        },
        defaultVariants: { size: "default" },
    },
);

type InputProps = Pick<
    React.ComponentProps<"input">,
    | "ref"
    | "className"
    | "id"
    | "type"
    | "value"
    | "onChange"
    | "onKeyDown"
    | "placeholder"
    | "disabled"
    | "readOnly"
    | "autoComplete"
    | "spellCheck"
    | "aria-label"
    | "aria-invalid"
> &
    VariantProps<typeof inputVariants> & { "data-slot"?: string | undefined };

/** Single-line text field; `xs` fits inside a list row. */
function Input({
    className,
    size,
    "data-slot": dataSlot = "input",
    ...props
}: InputProps) {
    return (
        <InputPrimitive
            data-slot={dataSlot}
            className={cn(inputVariants({ size }), className)}
            {...props}
        />
    );
}

export { Input };
