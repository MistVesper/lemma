import { mergeProps } from "@base-ui/react/merge-props";
import { useRender } from "@base-ui/react/use-render";
import { cva } from "class-variance-authority";
import type { VariantProps } from "class-variance-authority";

import { cn } from "@/ui/lib/cn";

const surfaceVariants = cva("border", {
    variants: {
        variant: {
            card: "rounded-lg border-border bg-surface-low p-4",
            strip: "rounded-lg border-border bg-surface-low px-3.5 py-2.5",
            inset: "overflow-hidden rounded-md border-border [a]:p-4 [a]:transition-colors [a]:duration-fast [a]:ease-enter [a]:hover:bg-hover [a]:focus-visible:bg-hover [a]:focus-visible:outline-hidden [a]:active:bg-selected [a]:motion-reduce:transition-none [a]:contrast-more:focus-visible:outline-2 [a]:contrast-more:focus-visible:outline-offset-2 [a]:contrast-more:focus-visible:outline-text [a]:contrast-more:focus-visible:outline-solid",
            floating:
                "rounded-md border-outline bg-surface-high p-0.5 shadow-raised",
        },
    },
});

/**
 * Bordered container drawn as the element `render` picks: a tonal `card` nested
 * in a dialog, a tonal `strip` of one line of controls, an `inset` that frames
 * a list or, as a link, one entry, or a `floating` holder of controls above the
 * page.
 */
function Surface({
    className,
    render,
    variant,
    ...props
}: useRender.ComponentProps<"div"> & {
    variant: NonNullable<VariantProps<typeof surfaceVariants>["variant"]>;
}) {
    return useRender({
        defaultTagName: "div",
        props: mergeProps<"div">(
            { className: cn(surfaceVariants({ variant }), className) },
            props,
        ),
        render,
        state: { slot: "surface", variant },
    });
}

export { Surface };
