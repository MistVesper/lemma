import { NumberField } from "@/ui/composites/NumberField";
import { Slider } from "@/ui/primitives/slider";

interface NumberParamFieldProps {
    min: number | undefined;
    max: number | undefined;
    step: number;
    integer: boolean;
    label: string;
    value: number;
    onChange: (value: number) => void;
}

/**
 * The value of a numeric request parameter: a slider across its declared bounds
 * beside the exact number; an unbounded parameter takes the number alone.
 */
export function NumberParamField({
    min,
    max,
    step,
    integer,
    label,
    value,
    onChange,
}: NumberParamFieldProps) {
    return (
        <div className="flex items-center justify-end gap-4">
            {min !== undefined && max !== undefined && (
                <div className="min-w-0 flex-1">
                    <Slider
                        aria-label={label}
                        value={value}
                        min={min}
                        max={max}
                        step={step}
                        onValueChange={(next) => onChange(next)}
                    />
                </div>
            )}
            <NumberField
                aria-label={label}
                value={value}
                min={min}
                max={max}
                step={step}
                integer={integer}
                width="sm"
                onValueChange={(next) => {
                    if (next !== null) {
                        onChange(next);
                    }
                }}
            />
        </div>
    );
}
