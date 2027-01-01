import type { ReactNode } from "react";
import { useTranslation } from "react-i18next";

import type { ParamCatalogItem } from "@/gen/wire/ParamCatalogItem";
import type { ParamDomain } from "@/gen/wire/ParamDomain";
import type { ParamSpec } from "@/gen/wire/ParamSpec";
import { BOOL_CHOICES } from "@/i18n/model-feature-keys";
import { NumberField } from "@/ui/composites/NumberField";
import { WireOptionMenu } from "@/ui/composites/WireOptionMenu";
import { WireValueSelect } from "@/ui/composites/WireValueSelect";

interface ParamDefaultFieldProps {
    spec: ParamSpec;
    catalog: ParamCatalogItem;
    onChange: (spec: ParamSpec) => void;
}

type DomainOf<Kind extends ParamDomain["kind"]> = Extract<
    ParamDomain,
    { kind: Kind }
>;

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
                    choices={BOOL_CHOICES}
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
                <InlineField label={t("provider.maxSequences")}>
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
                </InlineField>
            );
    }
}

function EnumField({ domain, catalog, onChange }: DomainFieldProps<"enum">) {
    const { t } = useTranslation();
    const template = catalog.template.domain;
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
            choices={template.kind === "enum" ? template.values : domain.values}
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
    const step = catalog.step ?? 1;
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
    const maxField = (label: string) => (
        <NumberField
            align="start"
            aria-label={label}
            value={max ?? null}
            min={min ?? floor}
            step={step}
            integer
            placeholder={t("provider.noLimit")}
            onValueChange={(next) => emit(min, next ?? undefined, value)}
        />
    );
    return (
        <div className="flex flex-col gap-2">
            <NumberField
                align="start"
                aria-label={t("provider.defaultValue")}
                value={value ?? null}
                min={min ?? floor}
                max={max}
                step={step}
                integer
                placeholder={t("provider.notSent")}
                onValueChange={(next) => emit(min, max, next ?? undefined)}
            />
            {floor === 1 && (
                <InlineField label={t("provider.upperLimit")}>
                    {maxField(t("provider.upperLimit"))}
                </InlineField>
            )}
            {floor !== 1 && (floor !== undefined || min !== undefined) && (
                <BoundFields
                    minField={
                        <NumberField
                            align="start"
                            aria-label={t("provider.rangeMin")}
                            value={min ?? null}
                            min={floor}
                            max={max}
                            step={step}
                            integer
                            placeholder={t("provider.noLimit")}
                            onValueChange={(next) =>
                                emit(next ?? floor, max, value)
                            }
                        />
                    }
                    maxField={maxField(t("provider.rangeMax"))}
                />
            )}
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
    const template = catalog.template.domain;
    const bounds = template.kind === "float_range" ? template : undefined;
    const step = catalog.step ?? 0.1;
    return (
        <div className="flex flex-col gap-2">
            <NumberField
                align="start"
                aria-label={t("provider.defaultValue")}
                value={value ?? null}
                min={min}
                max={max}
                step={step}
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
            <BoundFields
                minField={
                    <NumberField
                        align="start"
                        aria-label={t("provider.rangeMin")}
                        value={min}
                        min={bounds?.min}
                        max={max}
                        step={step}
                        onValueChange={(next) =>
                            onChange({ ...domain, min: next ?? min })
                        }
                    />
                }
                maxField={
                    <NumberField
                        align="start"
                        aria-label={t("provider.rangeMax")}
                        value={max}
                        min={min}
                        max={bounds?.max}
                        step={step}
                        onValueChange={(next) =>
                            onChange({ ...domain, max: next ?? max })
                        }
                    />
                }
            />
        </div>
    );
}

function BoundFields({
    minField,
    maxField,
}: {
    minField: ReactNode;
    maxField: ReactNode;
}) {
    const { t } = useTranslation();
    return (
        <div className="grid grid-cols-2 gap-2">
            <div className="flex min-w-0 flex-col gap-1">
                <FieldCaption text={t("provider.rangeMin")} />
                {minField}
            </div>
            <div className="flex min-w-0 flex-col gap-1">
                <FieldCaption text={t("provider.rangeMax")} />
                {maxField}
            </div>
        </div>
    );
}

function InlineField({
    label,
    children,
}: {
    label: string;
    children: ReactNode;
}) {
    return (
        <div className="flex items-center gap-2">
            <FieldCaption text={label} />
            <div className="min-w-0 flex-1">{children}</div>
        </div>
    );
}

/** Visible text of a field that carries the same accessible name itself. */
function FieldCaption({ text }: { text: string }) {
    return (
        <span
            aria-hidden="true"
            className="text-caption whitespace-nowrap text-text-tertiary"
        >
            {text}
        </span>
    );
}

function defaultOf<Value>(value: Value | undefined): { default_value?: Value } {
    return value === undefined ? {} : { default_value: value };
}
