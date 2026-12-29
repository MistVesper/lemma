import { useId } from "react";
import { useTranslation } from "react-i18next";

import { SettingsField } from "@/ui/composites/SettingsField";
import { NumberField } from "@/ui/primitives/number-field";
import { Slider } from "@/ui/primitives/slider";

import { formatContextWindow } from "../model-capabilities";

const STOPS = [
    4096, 8192, 16_384, 32_768, 65_536, 131_072, 200_000, 1_048_576, 2_097_152,
] as const;

const TICK_LABELS = STOPS.map(formatContextWindow);

/** Where the slider stands while the context window is unknown. */
const UNKNOWN_WINDOW_STOP = 131_072;

const INTEGER_FORMAT: Intl.NumberFormatOptions = { maximumFractionDigits: 0 };

/** The stop slider position `index` selects. */
function stopAt(index: number): number {
    return STOPS.slice(0, index + 1).reduce((_chosen, stop) => stop, STOPS[0]);
}

/** The slider position of the stop nearest `value` on a logarithmic scale. */
function nearestStop(value: number): number {
    const distances = STOPS.map((stop) => Math.abs(Math.log(stop / value)));
    return distances.indexOf(Math.min(...distances));
}

interface ContextWindowFieldProps {
    value: number | undefined;
    onChange: (value: number | undefined) => void;
}

/**
 * Context window of a model: a slider snapping to common sizes beside an exact
 * token count, which is empty while the window is unknown.
 */
export function ContextWindowField({
    value,
    onChange,
}: ContextWindowFieldProps) {
    const { t } = useTranslation();
    const id = useId();
    return (
        <SettingsField
            label={t("provider.contextWindow")}
            htmlFor={id}
        >
            <div className="flex w-full items-start gap-4">
                <div className="flex min-w-0 flex-1 flex-col gap-2 pt-2.5">
                    <Slider
                        aria-label={t("provider.contextWindow")}
                        value={nearestStop(value ?? UNKNOWN_WINDOW_STOP)}
                        min={0}
                        max={STOPS.length - 1}
                        step={1}
                        onValueChange={(index) => onChange(stopAt(index))}
                    />
                    <div
                        aria-hidden="true"
                        className="flex justify-between"
                    >
                        {TICK_LABELS.map((label) => (
                            <span
                                key={label}
                                className="flex w-0 justify-center text-caption whitespace-nowrap text-text-tertiary tabular-nums"
                            >
                                {label}
                            </span>
                        ))}
                    </div>
                </div>
                <div className="w-32 shrink-0">
                    <NumberField
                        id={id}
                        value={value ?? null}
                        min={1}
                        format={INTEGER_FORMAT}
                        onValueChange={(next) =>
                            onChange(
                                next === null ? undefined : Math.round(next),
                            )
                        }
                    />
                </div>
            </div>
        </SettingsField>
    );
}
