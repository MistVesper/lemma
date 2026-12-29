import { useTranslation } from "react-i18next";

import type { ParamCatalogItem } from "@/gen/wire/ParamCatalogItem";
import type { ParamDomain } from "@/gen/wire/ParamDomain";
import type { ParamSpec } from "@/gen/wire/ParamSpec";
import { NumberField } from "@/ui/primitives/number-field";

import { ConfigLine } from "./ConfigLine";

const INTEGER_FORMAT: Intl.NumberFormatOptions = { maximumFractionDigits: 0 };

type NumericParamDomain = Extract<
    ParamDomain,
    { kind: "int_range" | "float_range" | "string_list" }
>;

interface NumberFeatureFieldsProps {
    keyName: string;
    domain: NumericParamDomain;
    catalog: ParamCatalogItem;
    onChange: (spec: ParamSpec) => void;
}

/**
 * Numeric bounds and new-session default controls for `int_range`,
 * `float_range`, and `string_list` parameters.
 */
export function NumberFeatureFields({
    keyName,
    domain,
    catalog,
    onChange,
}: NumberFeatureFieldsProps) {
    const { t } = useTranslation();
    const template = catalog.template.domain;
    switch (domain.kind) {
        case "int_range": {
            const { min, max, default_value: def } = domain;
            const floor =
                template.kind === "int_range" ? template.min : undefined;
            const unbounded = floor === undefined && min === undefined;
            const step = catalog.step ?? 1;
            const emit = (
                nextMin: number | undefined,
                nextMax: number | undefined,
                nextDef: number | undefined,
            ) =>
                onChange({
                    key: keyName,
                    domain: {
                        kind: "int_range",
                        ...(nextMin === undefined ? {} : { min: nextMin }),
                        ...(nextMax === undefined ? {} : { max: nextMax }),
                        ...(nextDef === undefined
                            ? {}
                            : { default_value: nextDef }),
                    },
                });
            return (
                <>
                    {!unbounded && (
                        <>
                            {floor !== 1 && (
                                <NumberLine
                                    label={t("provider.rangeMin")}
                                    value={min}
                                    min={floor}
                                    max={max}
                                    step={step}
                                    integer
                                    placeholder={t("provider.noLimit")}
                                    onChange={(nextMin) =>
                                        emit(nextMin ?? floor, max, def)
                                    }
                                />
                            )}
                            <NumberLine
                                label={
                                    floor === 1
                                        ? t("provider.upperLimit")
                                        : t("provider.rangeMax")
                                }
                                value={max}
                                min={min ?? floor}
                                step={step}
                                integer
                                placeholder={t("provider.noLimit")}
                                onChange={(nextMax) => emit(min, nextMax, def)}
                            />
                        </>
                    )}
                    <NumberLine
                        label={t("provider.sessionDefault")}
                        value={def}
                        min={min ?? floor}
                        max={max}
                        step={step}
                        integer
                        placeholder={t("provider.notSent")}
                        onChange={(nextDef) => emit(min, max, nextDef)}
                    />
                </>
            );
        }
        case "float_range": {
            const { min, max, default_value: def } = domain;
            const bounds =
                template.kind === "float_range" ? template : undefined;
            const step = catalog.step ?? 0.1;
            const emit = (
                nextMin: number,
                nextMax: number,
                nextDef: number | undefined,
            ) =>
                onChange({
                    key: keyName,
                    domain: {
                        kind: "float_range",
                        min: nextMin,
                        max: nextMax,
                        ...(nextDef === undefined
                            ? {}
                            : { default_value: nextDef }),
                    },
                });
            return (
                <>
                    <NumberLine
                        label={t("provider.rangeMin")}
                        value={min}
                        min={bounds?.min}
                        max={max}
                        step={step}
                        integer={false}
                        placeholder={undefined}
                        onChange={(nextMin) => emit(nextMin ?? min, max, def)}
                    />
                    <NumberLine
                        label={t("provider.rangeMax")}
                        value={max}
                        min={min}
                        max={bounds?.max}
                        step={step}
                        integer={false}
                        placeholder={undefined}
                        onChange={(nextMax) => emit(min, nextMax ?? max, def)}
                    />
                    <NumberLine
                        label={t("provider.sessionDefault")}
                        value={def}
                        min={min}
                        max={max}
                        step={step}
                        integer={false}
                        placeholder={t("provider.notSent")}
                        onChange={(nextDef) => emit(min, max, nextDef)}
                    />
                </>
            );
        }
        case "string_list": {
            const current = domain.max_items;
            return (
                <NumberLine
                    label={t("provider.maxSequences")}
                    value={current}
                    min={1}
                    max={undefined}
                    integer
                    placeholder={undefined}
                    onChange={(maxItems) =>
                        onChange({
                            key: keyName,
                            domain: {
                                kind: "string_list",
                                max_items: maxItems ?? current,
                            },
                        })
                    }
                />
            );
        }
    }
}

interface NumberLineProps {
    label: string;
    value: number | undefined;
    min?: number | undefined;
    max?: number | undefined;
    step?: number | undefined;
    integer: boolean;
    placeholder: string | undefined;
    onChange: (value: number | undefined) => void;
}

function NumberLine({
    label,
    value,
    min,
    max,
    step,
    integer,
    placeholder,
    onChange,
}: NumberLineProps) {
    return (
        <ConfigLine label={label}>
            <div className="w-32">
                <NumberField
                    aria-label={label}
                    value={value ?? null}
                    min={min}
                    max={max}
                    step={step}
                    format={integer ? INTEGER_FORMAT : undefined}
                    placeholder={placeholder}
                    onValueChange={(next) => {
                        if (next === null) {
                            onChange(undefined);
                            return;
                        }
                        onChange(integer ? Math.round(next) : next);
                    }}
                />
            </div>
        </ConfigLine>
    );
}
