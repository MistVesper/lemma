import { ScrollArea as ScrollAreaPrimitive } from "@base-ui/react/scroll-area";

import { cn } from "@/ui/lib/cn";

const FADE_CLASS =
    "scroll-py-3.5 mask-[linear-gradient(to_bottom,transparent_0,#000_min(--spacing(3.5),var(--scroll-area-overflow-y-start,0px)),#000_calc(100%-min(--spacing(3.5),var(--scroll-area-overflow-y-end,0px))),transparent_100%)] mask-no-repeat contrast-more:mask-none forced-colors:mask-none";

type ScrollAreaProps = ScrollAreaPrimitive.Root.Props & {
    /** Fades the content toward each vertical edge that hides more of it. */
    fade: boolean;
    viewportProps?: Pick<
        ScrollAreaPrimitive.Viewport.Props,
        | "ref"
        | "id"
        | "role"
        | "tabIndex"
        | "aria-label"
        | "aria-multiselectable"
    >;
};

/**
 * Vertical scroll container with a thin scrollbar. Bound its height with a
 * fixed or maximum height, or as a flex child. The viewport takes keyboard
 * focus while its content overflows; pass `tabIndex: -1` in `viewportProps`
 * when the content manages focus itself.
 */
function ScrollArea({
    children,
    fade,
    viewportProps,
    ...props
}: ScrollAreaProps) {
    return (
        <ScrollAreaRoot {...props}>
            <ScrollAreaViewport
                fade={fade}
                {...viewportProps}
            >
                {children}
            </ScrollAreaViewport>
        </ScrollAreaRoot>
    );
}

/** The frame of a `ScrollAreaViewport`; it shows the focus of the viewport. */
function ScrollAreaRoot({
    className,
    children,
    ...props
}: ScrollAreaPrimitive.Root.Props) {
    return (
        <ScrollAreaPrimitive.Root
            data-slot="scroll-area"
            className={cn(
                "relative flex min-h-0 flex-col has-[>[data-slot=scroll-area-viewport]:focus-visible]:outline-hidden contrast-more:has-[>[data-slot=scroll-area-viewport]:focus-visible]:outline-2 contrast-more:has-[>[data-slot=scroll-area-viewport]:focus-visible]:-outline-offset-2 contrast-more:has-[>[data-slot=scroll-area-viewport]:focus-visible]:outline-text contrast-more:has-[>[data-slot=scroll-area-viewport]:focus-visible]:outline-solid forced-colors:has-[>[data-slot=scroll-area-viewport]:focus-visible]:-outline-offset-2",
                className,
            )}
            {...props}
        >
            {children}
            <ScrollAreaPrimitive.Scrollbar
                data-slot="scroll-area-scrollbar"
                className="flex w-2.5 touch-none border-l border-l-transparent p-px select-none"
            >
                <ScrollAreaPrimitive.Thumb
                    data-slot="scroll-area-thumb"
                    className="relative flex-1 rounded-full bg-outline"
                />
            </ScrollAreaPrimitive.Scrollbar>
        </ScrollAreaPrimitive.Root>
    );
}

/** The scrolling element of a `ScrollAreaRoot`. */
function ScrollAreaViewport({
    className,
    children,
    fade,
    ...props
}: ScrollAreaPrimitive.Viewport.Props & Pick<ScrollAreaProps, "fade">) {
    return (
        <ScrollAreaPrimitive.Viewport
            {...props}
            data-slot="scroll-area-viewport"
            className={cn(
                "min-h-0 flex-1 rounded-[inherit] outline-none data-has-overflow-y:overscroll-contain",
                fade && FADE_CLASS,
                className,
            )}
        >
            <ScrollAreaPrimitive.Content className="min-w-0!">
                {children}
            </ScrollAreaPrimitive.Content>
        </ScrollAreaPrimitive.Viewport>
    );
}

export { ScrollArea, ScrollAreaRoot, ScrollAreaViewport };
