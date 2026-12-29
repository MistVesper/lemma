import { NumberField } from "@/ui/primitives/number-field";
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

const INTEGER_FORMAT: Intl.NumberFormatOptions = { maximumFractionDigits: 0 };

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
        <div className="flex items-center gap-4">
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
            <div className="ml-auto w-28 shrink-0">
                <NumberField
                    aria-label={label}
                    value={value}
                    min={min}
                    max={max}
                    step={step}
                    format={integer ? INTEGER_FORMAT : undefined}
                    onValueChange={(next) => {
                        if (next !== null) {
                            onChange(integer ? Math.round(next) : next);
                        }
                    }}
                />
            </div>
        </div>
    );
}
