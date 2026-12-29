import XIcon from "lucide-react/icons/x";
import { useTranslation } from "react-i18next";

import type { ParamCatalogItem } from "@/gen/wire/ParamCatalogItem";
import type { ParamSpec } from "@/gen/wire/ParamSpec";
import { BOOL_CHOICES } from "@/i18n/model-feature-keys";
import { IconButton } from "@/ui/composites/IconButton";
import { WireValueSelect } from "@/ui/composites/WireValueSelect";
import { Surface } from "@/ui/primitives/surface";

import type { FeatureSummaryMeta } from "../model-features";
import { ChoiceFeatureFields } from "./ChoiceFeatureFields";
import { ConfigLine } from "./ConfigLine";
import { FeatureSummary } from "./FeatureSummary";
import { NumberFeatureFields } from "./NumberFeatureFields";

interface FeatureCardProps {
    entry: FeatureSummaryMeta;
    param?: { spec: ParamSpec; catalog: ParamCatalogItem } | undefined;
    onChangeParam?: ((spec: ParamSpec) => void) | undefined;
    onUnmount: () => void;
}

/**
 * A mounted web capability flag or request parameter card with its domain
 * controls and remove button.
 */
export function FeatureCard({
    entry,
    param,
    onChangeParam,
    onUnmount,
}: FeatureCardProps) {
    const { t } = useTranslation();
    return (
        <Surface variant="card">
            <div className="flex flex-col gap-4">
                <div className="flex items-start gap-2">
                    <div className="min-w-0 flex-1">
                        <FeatureSummary entry={entry} />
                    </div>
                    <IconButton
                        size="xs"
                        label={t("provider.unmountFeature", {
                            name: t(`modelFeature.${entry.key}.label`),
                        })}
                        onClick={onUnmount}
                    >
                        <XIcon />
                    </IconButton>
                </div>
                {param !== undefined && onChangeParam !== undefined && (
                    <ParamSpecFields
                        spec={param.spec}
                        catalog={param.catalog}
                        onChange={onChangeParam}
                    />
                )}
            </div>
        </Surface>
    );
}

function ParamSpecFields({
    spec,
    catalog,
    onChange,
}: {
    spec: ParamSpec;
    catalog: ParamCatalogItem;
    onChange: (spec: ParamSpec) => void;
}) {
    const { t } = useTranslation();
    const { key, domain } = spec;
    switch (domain.kind) {
        case "bool":
            return (
                <ConfigLine label={t("provider.sessionDefault")}>
                    <WireValueSelect
                        label={t("provider.sessionDefault")}
                        unsetLabel={t("provider.notSent")}
                        value={domain.default_value}
                        choices={BOOL_CHOICES}
                        onValueChange={(defaultValue) =>
                            onChange({
                                key,
                                domain: {
                                    kind: "bool",
                                    ...(defaultValue === undefined
                                        ? {}
                                        : { default_value: defaultValue }),
                                },
                            })
                        }
                    />
                </ConfigLine>
            );
        case "enum": {
            const template = catalog.template.domain;
            return (
                <ChoiceFeatureFields
                    keyName={key}
                    catalogValues={
                        template.kind === "enum" ? template.values : []
                    }
                    domain={domain}
                    onChange={onChange}
                />
            );
        }
        case "int_range":
        case "float_range":
        case "string_list":
            return (
                <NumberFeatureFields
                    keyName={key}
                    domain={domain}
                    catalog={catalog}
                    onChange={onChange}
                />
            );
    }
}
