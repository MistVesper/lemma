import { useTranslation } from "react-i18next";

import type { ParamCatalogItem } from "@/gen/wire/ParamCatalogItem";
import type { ParamDomain } from "@/gen/wire/ParamDomain";
import type { ParamSpec } from "@/gen/wire/ParamSpec";
import { wireOptions } from "@/i18n/model-feature-keys";
import { NumberField } from "@/ui/composites/NumberField";
import { WireOptionMenu } from "@/ui/composites/WireOptionMenu";
import { WireValueSelect } from "@/ui/composites/WireValueSelect";

import { defaultOf } from "../param-domain";
import type { DomainOf } from "../param-domain";
import { FieldCaption } from "./FieldCaption";
import { ParamBoundsPopover } from "./ParamBoundsPopover";

interface ParamDefaultFieldProps {
    spec: ParamSpec;
    catalog: ParamCatalogItem;
    onChange: (spec: ParamSpec) => void;
}

interface DomainFieldProps<Kind extends ParamDomain["kind"]> {
    domain: DomainOf<Kind>;
    catalog: ParamCatalogItem;
    onChange: (domain: DomainOf<Kind>) => void;
}

/**
 * Default value a mounted parameter sends, with the options or bounds its model
 * accepts; an unset default leaves the field out of requests.
 */
export function ParamDefaultField({
    spec: { key, domain },
    catalog,
    onChange,
}: ParamDefaultFieldProps) {
    const { t } = useTranslation();
    const emit = (next: ParamDomain) => onChange({ key, domain: next });
    switch (domain.kind) {
        case "bool":
            return (
                <WireValueSelect
                    label={t("provider.defaultValue")}
                    unsetLabel={t("provider.notSent")}
                    value={domain.default_value}
                    choices={wireOptions(t, key, [true, false])}
                    width="full"
                    onValueChange={(value) =>
                        emit({ kind: "bool", ...defaultOf(value) })
                    }
                />
            );
        case "enum":
            return (
                <EnumField
                    domain={domain}
                    catalog={catalog}
                    onChange={emit}
                />
            );
        case "int_range":
            return (
                <IntRangeField
                    domain={domain}
                    catalog={catalog}
                    onChange={emit}
                />
            );
        case "float_range":
            return (
                <FloatRangeField
                    domain={domain}
                    catalog={catalog}
                    onChange={emit}
                />
            );
        case "string_list":
            return (
                <div className="flex items-center gap-2">
                    <FieldCaption text={t("provider.maxSequences")} />
                    <div className="min-w-0 flex-1">
                        <NumberField
                            align="start"
                            aria-label={t("provider.maxSequences")}
                            value={domain.max_items}
                            min={1}
                            integer
                            onValueChange={(next) =>
                                emit({
                                    kind: "string_list",
                                    max_items: next ?? domain.max_items,
                                })
                            }
                        />
                    </div>
                </div>
            );
    }
}

function EnumField({ domain, catalog, onChange }: DomainFieldProps<"enum">) {
    const { t } = useTranslation();
    const { key, domain: template } = catalog.template;
    const emit = (values: string[], value: string | undefined) =>
        onChange({ kind: "enum", values, ...defaultOf(value) });
    return (
        <WireOptionMenu
            label={t("provider.defaultValue")}
            unsetLabel={t("provider.notSent")}
            optionsLabel={t("provider.customOptions")}
            addLabel={(name) => t("provider.mountFeature", { name })}
            removeLabel={(name) => t("provider.unmountFeature", { name })}
            value={domain.default_value}
            choices={wireOptions(
                t,
                key,
                template.kind === "enum" ? template.values : domain.values,
            )}
            allowed={domain.values}
            onValueChange={(value) => emit(domain.values, value)}
            onAllowedChange={(values) =>
                emit(
                    values,
                    values.find((value) => value === domain.default_value),
                )
            }
        />
    );
}

function IntRangeField({
    domain,
    catalog,
    onChange,
}: DomainFieldProps<"int_range">) {
    const { t } = useTranslation();
    const { min, max, default_value: value } = domain;
    const template = catalog.template.domain;
    const floor = template.kind === "int_range" ? template.min : undefined;
    const emit = (
        nextMin: number | undefined,
        nextMax: number | undefined,
        nextValue: number | undefined,
    ) =>
        onChange({
            kind: "int_range",
            ...(nextMin === undefined ? {} : { min: nextMin }),
            ...(nextMax === undefined ? {} : { max: nextMax }),
            ...defaultOf(nextValue),
        });
    return (
        <div className="flex items-center gap-2">
            <div className="min-w-0 flex-1">
                <NumberField
                    align="start"
                    aria-label={t("provider.defaultValue")}
                    value={value ?? null}
                    min={min ?? floor}
                    max={max}
                    step={catalog.step ?? 1}
                    integer
                    placeholder={t("provider.notSent")}
                    onValueChange={(next) => emit(min, max, next ?? undefined)}
                />
            </div>
            <ParamBoundsPopover
                domain={domain}
                catalog={catalog}
                onMinChange={(next) => emit(next ?? floor, max, value)}
                onMaxChange={(next) => emit(min, next, value)}
            />
        </div>
    );
}

function FloatRangeField({
    domain,
    catalog,
    onChange,
}: DomainFieldProps<"float_range">) {
    const { t } = useTranslation();
    const { min, max, default_value: value } = domain;
    return (
        <div className="flex items-center gap-2">
            <div className="min-w-0 flex-1">
                <NumberField
                    align="start"
                    aria-label={t("provider.defaultValue")}
                    value={value ?? null}
                    min={min}
                    max={max}
                    step={catalog.step ?? 0.1}
                    placeholder={t("provider.notSent")}
                    onValueChange={(next) =>
                        onChange({
                            kind: "float_range",
                            min,
                            max,
                            ...defaultOf(next ?? undefined),
                        })
                    }
                />
            </div>
            <ParamBoundsPopover
                domain={domain}
                catalog={catalog}
                onMinChange={(next) =>
                    onChange({ ...domain, min: next ?? min })
                }
                onMaxChange={(next) =>
                    onChange({ ...domain, max: next ?? max })
                }
            />
        </div>
    );
}
