import { useTranslation } from "react-i18next";

import {
    allowedChoices,
    allowedValues,
    keepAllowed,
} from "../feature-catalog/allowed-values";
import type { FeatureConfig } from "../feature-catalog/feature-config";
import { AllowedValues } from "./AllowedValues";
import { ConfigLine } from "./ConfigLine";
import { WireValueSelect } from "./WireValueSelect";

type CacheConfig = Extract<FeatureConfig, { kind: "cacheTtl" | "promptCache" }>;

type CacheDefault = NonNullable<CacheConfig["defaultValue"]>;

interface CacheFeatureFieldsProps {
    config: CacheConfig;
    onChange: (config: CacheConfig) => void;
}

/**
 * The cache TTLs a model accepts and the mode and TTL new sessions start with;
 * leaving both unset sends no cache field by default.
 */
export function CacheFeatureFields({
    config,
    onChange,
}: CacheFeatureFieldsProps) {
    const { t } = useTranslation();
    const allowed = allowedValues(config);
    const update = (nextAllowed: number[], next: CacheDefault) =>
        onChange({
            ...config,
            allowed: nextAllowed,
            defaultValue:
                next.mode === undefined && next.ttl === undefined
                    ? undefined
                    : next,
        });
    const mode = config.defaultValue?.mode;
    const ttl = config.defaultValue?.ttl;
    return (
        <>
            <ConfigLine label={t("provider.allowedValues")}>
                <AllowedValues
                    label={t("provider.allowedValues")}
                    choices={config.choices}
                    allowed={allowed}
                    onChange={(next) =>
                        update(next, { mode, ttl: keepAllowed(ttl, next) })
                    }
                />
            </ConfigLine>
            {config.modes.length > 0 && (
                <ConfigLine label={t("provider.defaultMode")}>
                    <WireValueSelect
                        label={t("provider.defaultMode")}
                        value={mode}
                        choices={config.modes}
                        onChange={(next) =>
                            update(config.allowed, { mode: next, ttl })
                        }
                    />
                </ConfigLine>
            )}
            <ConfigLine label={t("provider.defaultTtl")}>
                <WireValueSelect
                    label={t("provider.defaultTtl")}
                    value={ttl}
                    choices={allowedChoices(config)}
                    onChange={(next) =>
                        update(config.allowed, { mode, ttl: next })
                    }
                />
            </ConfigLine>
        </>
    );
}
