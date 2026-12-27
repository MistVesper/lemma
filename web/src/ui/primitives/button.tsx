import { Button as ButtonPrimitive } from "@base-ui/react/button";
import { cva } from "class-variance-authority";
import type { VariantProps } from "class-variance-authority";
import { LoaderCircleIcon } from "lucide-react";

import { cn } from "@/ui/lib/cn";

const buttonVariants = cva(
    "group/button inline-flex shrink-0 items-center justify-center border border-transparent bg-clip-padding font-medium whitespace-nowrap transition-[background-color,color,border-color,scale] duration-fast ease-enter select-none focus-visible:outline-hidden disabled:pointer-events-none disabled:opacity-50 aria-disabled:pointer-events-none aria-disabled:opacity-50 aria-invalid:border-danger motion-safe:not-aria-[haspopup]:active:scale-98 contrast-more:focus-visible:outline-2 contrast-more:focus-visible:outline-offset-2 contrast-more:focus-visible:outline-text contrast-more:focus-visible:outline-solid [&_svg]:pointer-events-none [&_svg]:shrink-0 [&_svg:not([class*='size-'])]:size-4",
    {
        variants: {
            variant: {
                default:
                    "bg-primary text-on-primary hover:bg-primary/88 focus-visible:bg-primary/88 active:bg-primary/80 disabled:bg-fill disabled:text-text-tertiary disabled:opacity-100",
                outline:
                    "border-transparent bg-fill text-text hover:bg-hover focus-visible:bg-hover active:bg-selected data-popup-open:bg-hover",
                ghost: "hover:bg-hover focus-visible:bg-hover active:bg-selected data-popup-open:bg-hover",
                quiet: "font-normal text-text-tertiary tabular-nums hover:bg-hover hover:text-text focus-visible:bg-hover focus-visible:text-text active:bg-selected data-popup-open:bg-hover data-popup-open:text-text",
                row: "w-full justify-start text-left font-normal text-text hover:bg-hover focus-visible:bg-hover active:bg-selected motion-safe:not-aria-[haspopup]:active:scale-100 data-active:bg-selected data-active:font-medium",
                destructive:
                    "bg-danger/12 text-danger hover:bg-danger/18 focus-visible:bg-danger/18 active:bg-danger/24",
                link: "text-brand underline-offset-4 hover:underline focus-visible:underline",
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
 * `loading` disables the button, keeps it focusable, and shows a spinner before
 * its content; `tone` reports an outcome: `success` colors only the icon,
 * `destructive` the border and text. `shape` picks corners by size or a `pill`.
 * The `quiet` variant opens details about metadata in its muted text color. The
 * `row` variant draws a list row and marks the current row through
 * `data-active`.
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
            focusableWhenDisabled={loading || undefined}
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
