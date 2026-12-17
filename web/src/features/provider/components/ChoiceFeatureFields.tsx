import { create } from "@bufbuild/protobuf";
import { useTranslation } from "react-i18next";

import { EnumDomainSchema, ParamSpecSchema } from "@/gen/lemma/v1/provider_pb";
import type { EnumDomain, ParamSpec } from "@/gen/lemma/v1/provider_pb";

import { AllowedValues } from "./AllowedValues";
import { ConfigLine } from "./ConfigLine";
import { WireValueSelect } from "./WireValueSelect";

interface ChoiceFeatureFieldsProps {
    keyName: string;
    catalogValues: readonly string[];
    domain: EnumDomain;
    onChange: (spec: ParamSpec) => void;
}

/**
 * The accepted wire values of a choice parameter and the default value new
 * sessions start with.
 */
export function ChoiceFeatureFields({
    keyName,
    catalogValues,
    domain,
    onChange,
}: ChoiceFeatureFieldsProps) {
    const { t } = useTranslation();
    const allChoices = catalogValues.length > 0 ? catalogValues : domain.values;
    const allowed = domain.values;
    const emit = (values: string[], defaultValue: string | undefined) =>
        onChange(
            create(ParamSpecSchema, {
                key: keyName,
                domain: {
                    case: "choice",
                    value: create(EnumDomainSchema, { values, defaultValue }),
                },
            }),
        );
    return (
        <>
            <ConfigLine label={t("provider.allowedValues")}>
                <AllowedValues
                    label={t("provider.allowedValues")}
                    choices={allChoices}
                    allowed={allowed}
                    onChange={(next) =>
                        emit(
                            next,
                            domain.defaultValue !== undefined &&
                                next.includes(domain.defaultValue)
                                ? domain.defaultValue
                                : undefined,
                        )
                    }
                />
            </ConfigLine>
            <ConfigLine label={t("provider.sessionDefault")}>
                <WireValueSelect
                    label={t("provider.sessionDefault")}
                    value={domain.defaultValue}
                    choices={allowed.map((wire) => [wire, wire] as const)}
                    onChange={(defaultValue) => emit(allowed, defaultValue)}
                />
            </ConfigLine>
        </>
    );
}
