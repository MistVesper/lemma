import { cva } from "class-variance-authority";
import type { VariantProps } from "class-variance-authority";
import type { ComponentProps } from "react";

import { cn } from "@/ui/lib/cn";

const textareaVariants = cva(
    "block field-sizing-content w-full min-w-0 resize-none text-text placeholder:text-text-tertiary disabled:cursor-not-allowed disabled:opacity-50",
    {
        variants: {
            variant: {
                fill: "min-h-16 rounded-lg border border-transparent bg-fill px-2.5 py-1.5 text-body transition-colors hover:bg-hover focus:bg-hover focus-visible:outline-hidden aria-invalid:border-danger contrast-more:focus-visible:outline-2 contrast-more:focus-visible:outline-offset-2 contrast-more:focus-visible:outline-text contrast-more:focus-visible:outline-solid",
                flush: "max-h-48 min-h-14 bg-transparent px-4 pt-3 pb-2 text-reading outline-none",
            },
        },
        defaultVariants: { variant: "fill" },
    },
);

/**
 * Multi-line text field that grows with its content. `flush` has no fill or
 * focus outline of its own, so the frame around it shows the focus.
 */
function Textarea({
    className,
    variant,
    ...props
}: ComponentProps<"textarea"> & VariantProps<typeof textareaVariants>) {
    return (
        <textarea
            data-slot="textarea"
            className={cn(textareaVariants({ variant }), className)}
            {...props}
        />
    );
}

export { Textarea };
