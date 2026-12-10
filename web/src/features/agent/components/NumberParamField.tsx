import { NumberField, Slider } from "@lemma/ui";

import type { RequestParam } from "@/features/provider";

type NumberConfig = Extract<RequestParam, { kind: "number" }>["config"];

interface NumberParamFieldProps {
    config: NumberConfig;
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
    config,
    label,
    value,
    onChange,
}: NumberParamFieldProps) {
    const { min, max, step, integer } = numberBounds(config);
    return (
        <div className="flex items-center gap-3">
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

function numberBounds(config: NumberConfig): {
    min: number | undefined;
    max: number | undefined;
    step: number;
    integer: boolean;
} {
    switch (config.kind) {
        case "range":
            return {
                min: config.min,
                max: config.max,
                step: config.step,
                integer: config.integer,
            };
        case "limit":
            return {
                min: 1,
                max: config.max > 0 ? config.max : undefined,
                step: 1,
                integer: true,
            };
        case "maxUses":
            return { min: 1, max: config.limit, step: 1, integer: true };
        case "seed":
            return { min: undefined, max: undefined, step: 1, integer: true };
    }
}
