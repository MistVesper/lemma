import { Button, XIcon } from "@lemma/ui";
import { useTranslation } from "react-i18next";

import { BOOL_CHOICES } from "../feature-catalog/allowed-values";
import type { FeatureConfig } from "../feature-catalog/feature-config";
import type { FeatureEntry } from "../model-features";
import { CacheFeatureFields } from "./CacheFeatureFields";
import { ChoiceFeatureFields } from "./ChoiceFeatureFields";
import { ConfigLine } from "./ConfigLine";
import { FeatureSummary } from "./FeatureSummary";
import { NumberFeatureFields } from "./NumberFeatureFields";
import { WireValueSelect } from "./WireValueSelect";

interface FeatureCardProps {
    entry: FeatureEntry;
    config: FeatureConfig;
    onChange: (config: FeatureConfig) => void;
    onUnmount: () => void;
}

/**
 * A mounted request feature of a model with the declaration controls its kind
 * needs and an unmount action.
 */
export function FeatureCard({
    entry,
    config,
    onChange,
    onUnmount,
}: FeatureCardProps) {
    const { t } = useTranslation();
    return (
        <div className="flex flex-col gap-3 rounded-md border border-border p-3">
            <div className="flex items-start gap-2">
                <div className="min-w-0 flex-1">
                    <FeatureSummary entry={entry} />
                </div>
                <Button
                    type="button"
                    variant="ghost"
                    size="icon-xs"
                    aria-label={t("provider.unmountFeature", {
                        name: t(`modelFeature.${entry.name}.label`),
                    })}
                    onClick={onUnmount}
                >
                    <XIcon />
                </Button>
            </div>
            <FeatureConfigFields
                config={config}
                onChange={onChange}
            />
        </div>
    );
}

function FeatureConfigFields({
    config,
    onChange,
}: {
    config: FeatureConfig;
    onChange: (config: FeatureConfig) => void;
}) {
    const { t } = useTranslation();
    switch (config.kind) {
        case "flag":
            return null;
        case "bool":
            return (
                <ConfigLine label={t("provider.sessionDefault")}>
                    <WireValueSelect
                        label={t("provider.sessionDefault")}
                        value={config.defaultValue}
                        choices={BOOL_CHOICES}
                        onChange={(defaultValue) =>
                            onChange({ ...config, defaultValue })
                        }
                    />
                </ConfigLine>
            );
        case "enum":
        case "thinkingTypes":
        case "searchContext":
            return (
                <ChoiceFeatureFields
                    config={config}
                    onChange={onChange}
                />
            );
        case "cacheTtl":
        case "promptCache":
            return (
                <CacheFeatureFields
                    config={config}
                    onChange={onChange}
                />
            );
        case "limit":
        case "range":
        case "seed":
        case "maxUses":
        case "stop":
            return (
                <NumberFeatureFields
                    config={config}
                    onChange={onChange}
                />
            );
    }
}
