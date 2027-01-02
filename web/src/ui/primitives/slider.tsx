import { Slider as SliderPrimitive } from "@base-ui/react/slider";

import { cn } from "@/ui/lib/cn";

/**
 * Slider with one labelled thumb per value. `valueText` is what assistive
 * technology announces instead of the number, and a `muted` tone marks a
 * position that stands for no value.
 */
function Slider<Value extends number | readonly number[]>({
    className,
    "aria-label": ariaLabel,
    valueText,
    tone = "default",
    ...props
}: SliderPrimitive.Root.Props<Value> & {
    valueText?: string | undefined;
    tone?: "default" | "muted" | undefined;
}) {
    const thumbs = [props.value ?? props.defaultValue].flat();

    return (
        <SliderPrimitive.Root
            data-slot="slider"
            className={cn(
                "data-horizontal:w-full data-vertical:h-full",
                className,
            )}
            {...props}
        >
            <SliderPrimitive.Control className="relative flex w-full touch-none items-center select-none data-disabled:opacity-50 data-vertical:h-full data-vertical:min-h-40 data-vertical:w-auto data-vertical:flex-col">
                <SliderPrimitive.Track
                    data-slot="slider-track"
                    className="relative grow overflow-hidden rounded-full bg-outline select-none data-horizontal:h-1 data-horizontal:w-full data-vertical:h-full data-vertical:w-1"
                >
                    <SliderPrimitive.Indicator
                        data-slot="slider-range"
                        className={cn(
                            "select-none data-horizontal:h-full data-vertical:w-full",
                            tone === "muted" ? "bg-outline" : "bg-primary",
                        )}
                    />
                </SliderPrimitive.Track>
                {thumbs.map((_, index) => (
                    <SliderPrimitive.Thumb
                        // oxlint-disable-next-line react/no-array-index-key -- a thumb's identity is its position in the value array, which must stay stable while dragging changes the values
                        key={index}
                        index={index}
                        aria-label={ariaLabel}
                        aria-valuetext={valueText}
                        data-slot="slider-thumb"
                        className={cn(
                            "relative block size-4 shrink-0 rounded-full border bg-surface transition-colors select-none after:absolute after:-inset-2 hover:bg-hover has-focus-visible:bg-selected has-focus-visible:outline-hidden data-dragging:bg-selected motion-reduce:transition-none contrast-more:has-focus-visible:outline-2 contrast-more:has-focus-visible:outline-offset-2 contrast-more:has-focus-visible:outline-text contrast-more:has-focus-visible:outline-solid data-disabled:pointer-events-none data-disabled:opacity-50",
                            tone === "muted"
                                ? "border-text-tertiary"
                                : "border-primary",
                        )}
                    />
                ))}
            </SliderPrimitive.Control>
        </SliderPrimitive.Root>
    );
}

export { Slider };
