import { NumberField as NumberFieldPrimitive } from "@base-ui/react/number-field";

import { Input } from "@/ui/primitives/input";

interface NumberFieldProps {
    value: number | null;
    onValueChange: (value: number | null) => void;
    min?: number | undefined;
    max?: number | undefined;
    step?: number | undefined;
    format?: Intl.NumberFormatOptions | undefined;
    disabled?: boolean | undefined;
    id?: string | undefined;
    placeholder?: string | undefined;
    "aria-label"?: string | undefined;
}

function NumberField({
    "aria-label": ariaLabel,
    placeholder,
    ...props
}: NumberFieldProps) {
    return (
        <NumberFieldPrimitive.Root
            data-slot="number-field"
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

export { NumberField };
