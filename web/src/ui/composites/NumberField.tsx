import { NumberField as NumberFieldPrimitive } from "@base-ui/react/number-field";

import { Input } from "@/ui/primitives/input";

type NumberFieldWidth = "sm" | "md";

interface NumberFieldProps {
    value: number | null;
    onValueChange: (value: number | null) => void;
    min?: number | undefined;
    max?: number | undefined;
    step?: number | undefined;
    format?: Intl.NumberFormatOptions | undefined;
    /** Formats as an ungrouped integer and rounds non-null emitted values. */
    integer?: boolean | undefined;
    /** Fixed root width (`sm`: 7rem, `md`: 8rem); defaults to parent width. */
    width?: NumberFieldWidth | undefined;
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
            <NumberFieldPrimitive.Group>
                <NumberFieldPrimitive.Input
                    aria-label={ariaLabel}
                    placeholder={placeholder}
                    render={
                        <Input className="text-right font-mono tabular-nums" />
                    }
                />
            </NumberFieldPrimitive.Group>
        </NumberFieldPrimitive.Root>
    );
}
