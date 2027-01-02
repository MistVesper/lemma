import { useId } from "react";
import { useTranslation } from "react-i18next";

import { NumberField } from "@/ui/composites/NumberField";
import { Slider } from "@/ui/primitives/slider";

import { formatContextWindow } from "../model-capabilities";
import { EditorField } from "./EditorField";

const STOPS = [
    4096, 8192, 16_384, 32_768, 65_536, 131_072, 200_000, 1_048_576, 2_097_152,
    4_194_304,
] as const;

const TICK_LABELS = STOPS.map(formatContextWindow);

/** Where the slider stands while the context window is unknown. */
const UNKNOWN_WINDOW_STOP = 131_072;

const LAST_POSITION = STOPS.length - 1;

/**
 * Where `value` stands on the slider: whole positions are stops, and a count
 * between two stops lies between them on a logarithmic scale.
 */
function sliderPosition(value: number): number {
    const upper = STOPS.findIndex((stop) => stop >= value);
    if (upper === -1) {
        return LAST_POSITION;
    }
    const ceiling = stopAt(upper);
    const floor = stopAt(upper - 1);
    return upper === 0
        ? 0
        : upper - Math.log(ceiling / value) / Math.log(ceiling / floor);
}

/** The stop an arrow, page, Home, or End key leads to from `position`. */
function keyboardStop(position: number, next: number): number {
    if (next === 0 || next === LAST_POSITION) {
        return next;
    }
    return next > position ? Math.floor(position) + 1 : Math.ceil(position) - 1;
}

/** The stop at slider position `index`, which is at least the first one. */
function stopAt(index: number): number {
    return STOPS.slice(0, index + 1).reduce((_chosen, stop) => stop, STOPS[0]);
}

interface ContextWindowFieldProps {
    value: number | undefined;
    onChange: (value: number | undefined) => void;
}

/**
 * Context window of a model: a slider over common sizes beside an exact token
 * count with its short form. The slider shows any count in place but picks only
 * common sizes, and stands muted while the window is unknown.
 */
export function ContextWindowField({
    value,
    onChange,
}: ContextWindowFieldProps) {
    const { t } = useTranslation();
    const id = useId();
    const unknown = value === undefined;
    const position = sliderPosition(value ?? UNKNOWN_WINDOW_STOP);
    const shortForm = unknown ? undefined : formatContextWindow(value);
    return (
        <EditorField
            label={t("provider.contextWindow")}
            htmlFor={id}
        >
            <div className="flex w-full items-start gap-4">
                <div className="flex min-w-0 flex-1 flex-col gap-2 pt-2.5">
                    <Slider
                        aria-label={t("provider.contextWindow")}
                        valueText={
                            shortForm ?? t("provider.contextWindowUnknown")
                        }
                        tone={unknown ? "muted" : "default"}
                        value={position}
                        min={0}
                        max={LAST_POSITION}
                        step={0.01}
                        onValueChange={(next, { reason }) =>
                            onChange(
                                stopAt(
                                    reason === "keyboard"
                                        ? keyboardStop(position, next)
                                        : Math.round(next),
                                ),
                            )
                        }
                    />
                    <div
                        aria-hidden="true"
                        className="flex justify-between"
                    >
                        {TICK_LABELS.map((label) => (
                            <span
                                key={label}
                                data-active={
                                    label === shortForm ? "" : undefined
                                }
                                className="flex w-0 justify-center text-caption whitespace-nowrap text-text-tertiary tabular-nums data-active:font-semibold data-active:text-text"
                            >
                                {label}
                            </span>
                        ))}
                    </div>
                </div>
                <NumberField
                    id={id}
                    value={value ?? null}
                    min={1}
                    integer
                    width="lg"
                    align="start"
                    placeholder={t("provider.contextWindowUnknown")}
                    suffix={shortForm}
                    onValueChange={(next) => onChange(next ?? undefined)}
                />
            </div>
        </EditorField>
    );
}
