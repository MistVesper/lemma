import { create } from "@bufbuild/protobuf";
import { useTranslation } from "react-i18next";

import { BoolDomainSchema, ParamSpecSchema } from "@/gen/lemma/v1/provider_pb";
import type { ParamCatalogItem, ParamSpec } from "@/gen/lemma/v1/provider_pb";
import { Button, XIcon } from "@/ui";

import { BOOL_CHOICES } from "../model-features";
import type { FeatureSummaryMeta } from "../model-features";
import { ChoiceFeatureFields } from "./ChoiceFeatureFields";
import { ConfigLine } from "./ConfigLine";
import { FeatureSummary } from "./FeatureSummary";
import { NumberFeatureFields } from "./NumberFeatureFields";
import { WireValueSelect } from "./WireValueSelect";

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
                        name: t(`modelFeature.${entry.key}.label`),
                    })}
                    onClick={onUnmount}
                >
                    <XIcon />
                </Button>
            </div>
            {param !== undefined && onChangeParam !== undefined && (
                <ParamSpecFields
                    spec={param.spec}
                    catalog={param.catalog}
                    onChange={onChangeParam}
                />
            )}
        </div>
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
    switch (spec.domain.case) {
        case "flag":
            return (
                <ConfigLine label={t("provider.sessionDefault")}>
                    <WireValueSelect
                        label={t("provider.sessionDefault")}
                        value={spec.domain.value.defaultValue}
                        choices={BOOL_CHOICES}
                        onChange={(defaultValue) =>
                            onChange(
                                create(ParamSpecSchema, {
                                    key: spec.key,
                                    domain: {
                                        case: "flag",
                                        value: create(BoolDomainSchema, {
                                            defaultValue,
                                        }),
                                    },
                                }),
                            )
                        }
                    />
                </ConfigLine>
            );
        case "choice": {
            const catalogValues =
                catalog.template?.domain.case === "choice"
                    ? catalog.template.domain.value.values
                    : [];
            return (
                <ChoiceFeatureFields
                    keyName={spec.key}
                    catalogValues={catalogValues}
                    domain={spec.domain.value}
                    onChange={onChange}
                />
            );
        }
        case "intRange":
        case "floatRange":
        case "stringList":
            return (
                <NumberFeatureFields
                    keyName={spec.key}
                    domain={spec.domain}
                    catalog={catalog}
                    onChange={onChange}
                />
            );
        case undefined:
            return null;
    }
}
