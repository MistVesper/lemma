import { useTranslation } from "react-i18next";

import type { ParamCatalogItem } from "@/gen/wire/ParamCatalogItem";
import { NumberField } from "@/ui/composites/NumberField";
import { RangePopover } from "@/ui/composites/RangePopover";

import { formatBound } from "../param-domain";
import type { RangeDomain } from "../param-domain";
import { FieldCaption } from "./FieldCaption";

interface ParamBoundsPopoverProps {
    domain: RangeDomain;
    catalog: ParamCatalogItem;
    onMinChange: (min: number | undefined) => void;
    onMaxChange: (max: number | undefined) => void;
}

/**
 * Button with the range a numeric parameter accepts and a popover editing it. A
 * count that starts at 1 has only an upper limit, and an integer without bounds
 * in the catalog has no button.
 */
export function ParamBoundsPopover({
    domain: { kind, min, max },
    catalog: {
        step,
        template: { domain: template },
    },
    onMinChange,
    onMaxChange,
}: ParamBoundsPopoverProps) {
    const { t } = useTranslation();
    const integer = kind === "int_range";
    const bounds = template.kind === kind ? template : undefined;
    const floor = bounds?.min;
    if (floor === undefined && min === undefined) {
        return null;
    }
    const limitOnly = integer && floor === 1;
    const noLimit = t("provider.noLimit");
    const shared = {
        align: "start",
        step: step ?? (integer ? 1 : 0.1),
        integer,
        placeholder: integer ? noLimit : undefined,
    } as const;
    const maxLabel = t(limitOnly ? "provider.upperLimit" : "provider.rangeMax");
    return (
        <RangePopover
            title={t("provider.allowedRange")}
            summary={summaryOf(limitOnly ? undefined : min, max) ?? noLimit}
        >
            <div className="flex gap-2">
                {!limitOnly && (
                    <div className="flex min-w-0 flex-1 flex-col gap-1">
                        <FieldCaption text={t("provider.rangeMin")} />
                        <NumberField
                            {...shared}
                            aria-label={t("provider.rangeMin")}
                            value={min ?? null}
                            min={floor}
                            max={max}
                            onValueChange={(next) =>
                                onMinChange(next ?? undefined)
                            }
                        />
                    </div>
                )}
                <div className="flex min-w-0 flex-1 flex-col gap-1">
                    <FieldCaption text={maxLabel} />
                    <NumberField
                        {...shared}
                        aria-label={maxLabel}
                        value={max ?? null}
                        min={min ?? floor}
                        max={integer ? undefined : bounds?.max}
                        onValueChange={(next) => onMaxChange(next ?? undefined)}
                    />
                </div>
            </div>
        </RangePopover>
    );
}

/** The range from `min` to `max` in short form; nothing without bounds. */
function summaryOf(
    min: number | undefined,
    max: number | undefined,
): string | undefined {
    if (min === undefined) {
        return max === undefined ? undefined : `≤${formatBound(max)}`;
    }
    return max === undefined
        ? `≥${formatBound(min)}`
        : `${formatBound(min)}–${formatBound(max)}`;
}
