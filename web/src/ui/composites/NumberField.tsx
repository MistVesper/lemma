import { NumberField as NumberFieldPrimitive } from "@base-ui/react/number-field";

import { cn } from "@/ui/lib/cn";
import { Input } from "@/ui/primitives/input";

type NumberFieldWidth = "sm" | "md" | "lg";

interface NumberFieldProps {
    value: number | null;
    onValueChange: (value: number | null) => void;
    min?: number | undefined;
    max?: number | undefined;
    step?: number | undefined;
    format?: Intl.NumberFormatOptions | undefined;
    /** Formats as an ungrouped integer and rounds non-null emitted values. */
    integer?: boolean | undefined;
    /**
     * Fixed root width (`sm`: 7rem, `md`: 8rem, `lg`: 9rem); defaults to parent
     * width.
     */
    width?: NumberFieldWidth | undefined;
    /** Muted note at the end of the field, such as the value in a short form. */
    suffix?: string | undefined;
    /** Side the digits stand on; `suffix` needs them at the `start`. */
    align?: "start" | "end" | undefined;
    disabled?: boolean | undefined;
    id?: string | undefined;
    placeholder?: string | undefined;
    "aria-label"?: string | undefined;
}

const INTEGER_FORMAT: Intl.NumberFormatOptions = {
    maximumFractionDigits: 0,
    useGrouping: false,
};

const WIDTH_CLASSES: Record<NumberFieldWidth, string> = {
    sm: "w-28 shrink-0",
    md: "w-32 shrink-0",
    lg: "w-36 shrink-0",
};

/**
 * Numeric input composed from Base UI `NumberField` and `Input`, with optional
 * ungrouped integer formatting and fixed root widths.
 */
export function NumberField({
    "aria-label": ariaLabel,
    placeholder,
    format,
    integer = false,
    width,
    suffix,
    align = suffix === undefined ? "end" : "start",
    onValueChange,
    ...props
}: NumberFieldProps) {
    return (
        <NumberFieldPrimitive.Root
            data-slot="number-field"
            className={width === undefined ? undefined : WIDTH_CLASSES[width]}
            format={format ?? (integer ? INTEGER_FORMAT : undefined)}
            onValueChange={(next) =>
                onValueChange(
                    next === null ? null : integer ? Math.round(next) : next,
                )
            }
            {...props}
        >
            <NumberFieldPrimitive.Group className="relative">
                <NumberFieldPrimitive.Input
                    aria-label={ariaLabel}
                    placeholder={placeholder}
                    render={
                        <Input
                            className={cn(
                                "font-mono tabular-nums",
                                align === "end" && "text-right",
                                suffix !== undefined && "pr-14",
                            )}
                        />
                    }
                />
                {suffix !== undefined && (
                    <span
                        aria-hidden="true"
                        className="pointer-events-none absolute inset-y-0 right-2.5 flex items-center text-small text-text-secondary tabular-nums"
                    >
                        {suffix}
                    </span>
                )}
            </NumberFieldPrimitive.Group>
        </NumberFieldPrimitive.Root>
    );
}
