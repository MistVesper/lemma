import { create } from "@bufbuild/protobuf";
import { useTranslation } from "react-i18next";

import {
    FloatRangeDomainSchema,
    IntRangeDomainSchema,
    ParamSpecSchema,
    StringListDomainSchema,
} from "@/gen/lemma/v1/provider_pb";
import type { ParamCatalogItem, ParamSpec } from "@/gen/lemma/v1/provider_pb";
import { NumberField } from "@/ui";

import { ConfigLine } from "./ConfigLine";

const MAX_STRING_LIST_CAP = 64;
const INTEGER_FORMAT: Intl.NumberFormatOptions = { maximumFractionDigits: 0 };

type NumericParamDomain = Extract<
    ParamSpec["domain"],
    { case: "intRange" | "floatRange" | "stringList" }
>;

interface NumberFeatureFieldsProps {
    keyName: string;
    domain: NumericParamDomain;
    catalog: ParamCatalogItem;
    onChange: (spec: ParamSpec) => void;
}

/**
 * Numeric bounds and new-session default controls for `intRange`, `floatRange`,
 * and `stringList` parameters.
 */
export function NumberFeatureFields({
    keyName,
    domain,
    catalog,
    onChange,
}: NumberFeatureFieldsProps) {
    const { t } = useTranslation();
    const template = catalog.template?.domain;
    switch (domain.case) {
        case "intRange": {
            const min = toOptNum(domain.value.min);
            const max = toOptNum(domain.value.max);
            const def = toOptNum(domain.value.defaultValue);
            const floor =
                template?.case === "intRange"
                    ? toOptNum(template.value.min)
                    : undefined;
            const unbounded = floor === undefined && min === undefined;
            const step = catalog.step ?? 1;
            const emit = (
                nextMin: number | undefined,
                nextMax: number | undefined,
                nextDef: number | undefined,
            ) =>
                onChange(
                    create(ParamSpecSchema, {
                        key: keyName,
                        domain: {
                            case: "intRange",
                            value: create(IntRangeDomainSchema, {
                                min: toOptBig(nextMin),
                                max: toOptBig(nextMax),
                                defaultValue: toOptBig(nextDef),
                            }),
                        },
                    }),
                );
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
        case "floatRange": {
            const { min, max, defaultValue } = domain.value;
            const floor =
                template?.case === "floatRange"
                    ? template.value.min
                    : undefined;
            const ceiling =
                template?.case === "floatRange"
                    ? template.value.max
                    : undefined;
            const step = catalog.step ?? 0.1;
            const emit = (
                nextMin: number,
                nextMax: number,
                nextDef: number | undefined,
            ) =>
                onChange(
                    create(ParamSpecSchema, {
                        key: keyName,
                        domain: {
                            case: "floatRange",
                            value: create(FloatRangeDomainSchema, {
                                min: nextMin,
                                max: nextMax,
                                defaultValue: nextDef,
                            }),
                        },
                    }),
                );
            return (
                <>
                    <NumberLine
                        label={t("provider.rangeMin")}
                        value={min}
                        min={floor}
                        max={max}
                        step={step}
                        integer={false}
                        placeholder={undefined}
                        onChange={(nextMin) =>
                            emit(nextMin ?? min, max, defaultValue)
                        }
                    />
                    <NumberLine
                        label={t("provider.rangeMax")}
                        value={max}
                        min={min}
                        max={ceiling}
                        step={step}
                        integer={false}
                        placeholder={undefined}
                        onChange={(nextMax) =>
                            emit(min, nextMax ?? max, defaultValue)
                        }
                    />
                    <NumberLine
                        label={t("provider.sessionDefault")}
                        value={defaultValue}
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
        case "stringList": {
            const current = domain.value.maxItems;
            return (
                <NumberLine
                    label={t("provider.maxSequences")}
                    value={current}
                    min={1}
                    max={MAX_STRING_LIST_CAP}
                    integer
                    placeholder={undefined}
                    onChange={(maxItems) =>
                        onChange(
                            create(ParamSpecSchema, {
                                key: keyName,
                                domain: {
                                    case: "stringList",
                                    value: create(StringListDomainSchema, {
                                        maxItems: maxItems ?? current,
                                    }),
                                },
                            }),
                        )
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

function toOptNum(value: bigint | undefined): number | undefined {
    return value === undefined ? undefined : Number(value);
}

function toOptBig(value: number | undefined): bigint | undefined {
    return value === undefined ? undefined : BigInt(Math.round(value));
}
