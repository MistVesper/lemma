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

type ChoiceConfig = Extract<
    FeatureConfig,
    { kind: "enum" | "thinkingTypes" | "searchContext" }
>;

interface ChoiceFeatureFieldsProps {
    config: ChoiceConfig;
    onChange: (config: ChoiceConfig) => void;
}

/**
 * The accepted wire values of a choice feature and the one new sessions start
 * with.
 */
export function ChoiceFeatureFields({
    config,
    onChange,
}: ChoiceFeatureFieldsProps) {
    const { t } = useTranslation();
    const allowed = allowedValues(config);
    return (
        <>
            <ConfigLine label={t("provider.allowedValues")}>
                <AllowedValues
                    label={t("provider.allowedValues")}
                    choices={config.choices}
                    allowed={allowed}
                    onChange={(next) =>
                        onChange({
                            ...config,
                            allowed: next,
                            defaultValue: keepAllowed(
                                config.defaultValue,
                                next,
                            ),
                        })
                    }
                />
            </ConfigLine>
            <ConfigLine label={t("provider.sessionDefault")}>
                <WireValueSelect
                    label={t("provider.sessionDefault")}
                    value={config.defaultValue}
                    choices={allowedChoices(config)}
                    onChange={(defaultValue) =>
                        onChange({ ...config, defaultValue })
                    }
                />
            </ConfigLine>
        </>
    );
}
