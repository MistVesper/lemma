import { Slider as SliderPrimitive } from "@base-ui/react/slider";

import { cn } from "@/ui/lib/cn";

function Slider<Value extends number | readonly number[]>({
    className,
    "aria-label": ariaLabel,
    ...props
}: SliderPrimitive.Root.Props<Value>) {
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
                        className="bg-primary select-none data-horizontal:h-full data-vertical:w-full"
                    />
                </SliderPrimitive.Track>
                {thumbs.map((_, index) => (
                    <SliderPrimitive.Thumb
                        // oxlint-disable-next-line react/no-array-index-key -- a thumb's identity is its position in the value array, which must stay stable while dragging changes the values
                        key={index}
                        index={index}
                        aria-label={ariaLabel}
                        data-slot="slider-thumb"
                        className="relative block size-4 shrink-0 rounded-full border border-primary bg-surface transition-[color,box-shadow] select-none after:absolute after:-inset-2 focus-within:ring-3 focus-within:ring-brand/50 hover:ring-3 hover:ring-brand/25 data-dragging:ring-3 data-dragging:ring-brand/50 motion-reduce:transition-none data-disabled:pointer-events-none data-disabled:opacity-50"
                    />
                ))}
            </SliderPrimitive.Control>
        </SliderPrimitive.Root>
    );
}

export { Slider };
