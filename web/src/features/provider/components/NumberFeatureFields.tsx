import { NumberField } from "@lemma/ui";
import { useTranslation } from "react-i18next";

import type { FeatureConfig } from "../feature-catalog/feature-config";
import { ConfigLine } from "./ConfigLine";

type NumberConfig = Extract<
    FeatureConfig,
    { kind: "limit" | "range" | "seed" | "maxUses" | "stop" }
>;

interface NumberFeatureFieldsProps {
    config: NumberConfig;
    onChange: (config: NumberConfig) => void;
}

/**
 * The numeric bounds a model accepts for a feature and the value new sessions
 * start with; an empty default sends nothing until the session switches it on.
 */
export function NumberFeatureFields({
    config,
    onChange,
}: NumberFeatureFieldsProps) {
    const { t } = useTranslation();
    switch (config.kind) {
        case "limit":
            return (
                <>
                    <NumberLine
                        label={t("provider.upperLimit")}
                        value={config.max === 0 ? undefined : config.max}
                        min={1}
                        integer
                        placeholder={t("provider.noLimit")}
                        onChange={(max) =>
                            onChange({ ...config, max: max ?? 0 })
                        }
                    />
                    <NumberLine
                        label={t("provider.sessionDefault")}
                        value={config.defaultValue}
                        min={1}
                        max={config.max === 0 ? undefined : config.max}
                        integer
                        placeholder={t("provider.notSent")}
                        onChange={(defaultValue) =>
                            onChange({ ...config, defaultValue })
                        }
                    />
                </>
            );
        case "range":
            return (
                <>
                    <NumberLine
                        label={t("provider.rangeMin")}
                        value={config.min}
                        min={config.floor}
                        max={config.max}
                        step={config.step}
                        integer={config.integer}
                        placeholder={undefined}
                        onChange={(min) =>
                            onChange({ ...config, min: min ?? config.min })
                        }
                    />
                    <NumberLine
                        label={t("provider.rangeMax")}
                        value={config.max}
                        min={config.min}
                        max={config.ceiling}
                        step={config.step}
                        integer={config.integer}
                        placeholder={undefined}
                        onChange={(max) =>
                            onChange({ ...config, max: max ?? config.max })
                        }
                    />
                    <NumberLine
                        label={t("provider.sessionDefault")}
                        value={config.defaultValue}
                        min={config.min}
                        max={config.max}
                        step={config.step}
                        integer={config.integer}
                        placeholder={t("provider.notSent")}
                        onChange={(defaultValue) =>
                            onChange({ ...config, defaultValue })
                        }
                    />
                </>
            );
        case "seed":
            return (
                <NumberLine
                    label={t("provider.sessionDefault")}
                    value={config.defaultValue}
                    integer
                    placeholder={t("provider.notSent")}
                    onChange={(defaultValue) =>
                        onChange({ ...config, defaultValue })
                    }
                />
            );
        case "maxUses":
            return (
                <>
                    <NumberLine
                        label={t("provider.upperLimit")}
                        value={config.limit}
                        min={1}
                        integer
                        placeholder={t("provider.noLimit")}
                        onChange={(limit) => onChange({ ...config, limit })}
                    />
                    <NumberLine
                        label={t("provider.sessionDefault")}
                        value={config.defaultValue}
                        min={1}
                        max={config.limit}
                        integer
                        placeholder={t("provider.notSent")}
                        onChange={(defaultValue) =>
                            onChange({ ...config, defaultValue })
                        }
                    />
                </>
            );
        case "stop":
            return (
                <NumberLine
                    label={t("provider.maxSequences")}
                    value={config.maxSequences}
                    min={1}
                    max={config.cap}
                    integer
                    placeholder={undefined}
                    onChange={(maxSequences) =>
                        onChange({
                            ...config,
                            maxSequences: maxSequences ?? config.maxSequences,
                        })
                    }
                />
            );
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

const INTEGER_FORMAT: Intl.NumberFormatOptions = { maximumFractionDigits: 0 };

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
