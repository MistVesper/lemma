import { useTranslation } from "react-i18next";

import type { ParamDomain } from "@/gen/wire/ParamDomain";
import type { ParamSpec } from "@/gen/wire/ParamSpec";
import { WireValueSelect } from "@/ui/composites/WireValueSelect";

import { AllowedValues } from "./AllowedValues";
import { ConfigLine } from "./ConfigLine";

interface ChoiceFeatureFieldsProps {
    keyName: string;
    catalogValues: readonly string[];
    domain: Extract<ParamDomain, { kind: "enum" }>;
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
        onChange({
            key: keyName,
            domain: {
                kind: "enum",
                values,
                ...(defaultValue === undefined
                    ? {}
                    : { default_value: defaultValue }),
            },
        });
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
                            domain.default_value !== undefined &&
                                next.includes(domain.default_value)
                                ? domain.default_value
                                : undefined,
                        )
                    }
                />
            </ConfigLine>
            <ConfigLine label={t("provider.sessionDefault")}>
                <WireValueSelect
                    label={t("provider.sessionDefault")}
                    unsetLabel={t("provider.notSent")}
                    value={domain.default_value}
                    choices={allowed.map((wire) => [wire, wire] as const)}
                    onValueChange={(defaultValue) =>
                        emit(allowed, defaultValue)
                    }
                />
            </ConfigLine>
        </>
    );
}
