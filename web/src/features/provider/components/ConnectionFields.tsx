import { useId } from "react";
import type { ReactNode } from "react";
import { useTranslation } from "react-i18next";

import type { ApiFormat } from "@/gen/wire/ApiFormat";
import { SettingsField } from "@/ui/composites/SettingsField";
import { Input } from "@/ui/primitives/input";

import { CONNECTION_PLACEHOLDERS } from "../connection";
import type { ConnectionValues } from "../connection";
import { ApiKeyField } from "./ApiKeyField";

interface ConnectionFieldsProps {
    apiFormat: ApiFormat;
    values: ConnectionValues;
    apiKeyDescription: string | undefined;
    baseUrlError: ReactNode | undefined;
    onChange: (values: ConnectionValues) => void;
}

/** API key, base URL, and request path override of an endpoint. */
export function ConnectionFields({
    apiFormat,
    values,
    apiKeyDescription,
    baseUrlError,
    onChange,
}: ConnectionFieldsProps) {
    const { t } = useTranslation();
    const baseUrlId = useId();
    const apiPathId = useId();
    const placeholders = CONNECTION_PLACEHOLDERS[apiFormat];
    const baseUrlViolated = baseUrlError !== undefined && baseUrlError !== null;

    return (
        <>
            <ApiKeyField
                value={values.apiKey}
                description={apiKeyDescription}
                onChange={(apiKey) => onChange({ ...values, apiKey })}
            />
            <SettingsField
                label={t("provider.baseUrl")}
                htmlFor={baseUrlId}
                error={baseUrlError}
            >
                <Input
                    id={baseUrlId}
                    value={values.baseUrl}
                    onChange={(e) =>
                        onChange({ ...values, baseUrl: e.target.value })
                    }
                    placeholder={placeholders.baseUrl}
                    aria-invalid={baseUrlViolated}
                />
            </SettingsField>
            <SettingsField
                label={t("provider.apiPath")}
                htmlFor={apiPathId}
                description={
                    apiFormat === "google-generative-ai"
                        ? t("provider.googleApiPathDesc")
                        : undefined
                }
            >
                <Input
                    id={apiPathId}
                    value={values.apiPath}
                    onChange={(e) =>
                        onChange({ ...values, apiPath: e.target.value })
                    }
                    placeholder={placeholders.apiPath}
                />
            </SettingsField>
        </>
    );
}
