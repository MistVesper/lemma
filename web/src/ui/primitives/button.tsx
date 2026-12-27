import { Button as ButtonPrimitive } from "@base-ui/react/button";
import { cva } from "class-variance-authority";
import type { VariantProps } from "class-variance-authority";
import { LoaderCircleIcon } from "lucide-react";

import { cn } from "@/ui/lib/cn";

const buttonVariants = cva(
    "group/button inline-flex shrink-0 items-center justify-center border border-transparent bg-clip-padding font-medium whitespace-nowrap transition-all outline-none select-none focus-visible:border-brand focus-visible:ring-3 focus-visible:ring-brand/25 not-aria-[haspopup]:active:translate-y-px disabled:pointer-events-none disabled:opacity-50 aria-invalid:border-danger aria-invalid:ring-3 aria-invalid:ring-danger/25 [&_svg]:pointer-events-none [&_svg]:shrink-0 [&_svg:not([class*='size-'])]:size-4",
    {
        variants: {
            variant: {
                default: "bg-primary text-on-primary hover:bg-primary/85",
                outline:
                    "border-transparent bg-fill text-text hover:bg-hover aria-expanded:bg-hover",
                ghost: "hover:bg-hover aria-expanded:bg-hover",
                row: "w-full justify-start text-left font-normal text-text hover:bg-hover data-active:bg-selected data-active:font-medium",
                destructive:
                    "bg-danger/12 text-danger hover:bg-danger/18 focus-visible:border-danger focus-visible:ring-danger/25",
                link: "text-brand underline-offset-4 hover:underline",
            },
            size: {
                default:
                    "h-8 gap-1.5 px-2.5 text-body has-data-[icon=inline-end]:pr-2 has-data-[icon=inline-start]:pl-2",
                xs: "h-6 gap-1 px-2 text-caption has-data-[icon=inline-end]:pr-1.5 has-data-[icon=inline-start]:pl-1.5 [&_svg:not([class*='size-'])]:size-3.5",
                sm: "h-7 gap-1 px-2.5 text-small has-data-[icon=inline-end]:pr-1.5 has-data-[icon=inline-start]:pl-1.5 [&_svg:not([class*='size-'])]:size-3.5",
                icon: "size-8",
                "icon-xs": "size-6 [&_svg:not([class*='size-'])]:size-3.5",
                "icon-sm": "size-7",
            },
            tone: {
                default: "",
                success: "[&_svg]:text-success",
                destructive: "border-danger/40 text-danger",
            },
            shape: { default: "rounded-md", pill: "rounded-full" },
        },
        compoundVariants: [
            {
                variant: "row",
                size: "default",
                class: "px-2 text-small has-data-[icon=inline-start]:pl-2",
            },
            { shape: "default", size: ["xs", "icon-xs"], class: "rounded-sm" },
        ],
        defaultVariants: {
            variant: "default",
            size: "default",
            tone: "default",
            shape: "default",
        },
    },
);

/**
 * `loading` disables the button and shows a spinner before its content; `tone`
 * reports an outcome: `success` colors only the icon, `destructive` the border
 * and text. `shape` picks corners by size or a `pill`. The `row` variant draws
 * a list row and marks the current row through `data-active`.
 */
function Button({
    className,
    variant = "default",
    size = "default",
    tone = "default",
    shape = "default",
    loading = false,
    disabled,
    children,
    ...props
}: ButtonPrimitive.Props &
    VariantProps<typeof buttonVariants> & { loading?: boolean }) {
    return (
        <ButtonPrimitive
            data-slot="button"
            className={cn(
                buttonVariants({ variant, size, tone, shape }),
                className,
            )}
            disabled={disabled === true || loading}
            aria-busy={loading || undefined}
            {...props}
        >
            {loading && (
                <LoaderCircleIcon
                    aria-hidden="true"
                    className="animate-spin"
                />
            )}
            {children}
        </ButtonPrimitive>
    );
}

export { Button };
