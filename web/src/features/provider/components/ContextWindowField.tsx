import { NumberField, SettingsField, Slider } from "@lemma/ui";
import { useId } from "react";
import { useTranslation } from "react-i18next";

import { formatContextWindow } from "../model-capabilities";

const STOPS = [
    4096, 8192, 16_384, 32_768, 65_536, 131_072, 200_000, 1_048_576, 2_097_152,
];

const TICK_LABELS = ["0", ...STOPS.map(formatContextWindow)];

const INTEGER_FORMAT: Intl.NumberFormatOptions = { maximumFractionDigits: 0 };

interface ContextWindowFieldProps {
    value: number | undefined;
    onChange: (value: number | undefined) => void;
}

/**
 * Context window of a model: a slider snapping to common sizes beside an exact
 * token count; the leftmost stop and an empty count leave it unset.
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
            description={t("provider.contextWindowDesc")}
        >
            <div className="flex w-full items-start gap-4">
                <div className="flex min-w-0 flex-1 flex-col gap-2 pt-2.5">
                    <Slider
                        aria-label={t("provider.contextWindow")}
                        value={
                            value === undefined
                                ? 0
                                : STOPS.filter((stop) => stop <= value).length
                        }
                        min={0}
                        max={STOPS.length}
                        step={1}
                        onValueChange={(index) => onChange(STOPS[index - 1])}
                    />
                    <div
                        aria-hidden="true"
                        className="flex justify-between"
                    >
                        {TICK_LABELS.map((label) => (
                            <span
                                key={label}
                                className="flex w-0 justify-center text-caption whitespace-nowrap text-subtle-foreground tabular-nums"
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
                        placeholder={t("provider.contextWindowUnset")}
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
