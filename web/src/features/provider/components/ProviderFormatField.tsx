import { useId } from "react";
import { useTranslation } from "react-i18next";

import type { ApiFormat } from "@/gen/wire/ApiFormat";
import { Badge, SettingsField } from "@/ui";

import { API_FORMAT_I18N_KEYS } from "../api-format";
import type { Provider } from "../store";
import { ApiFormatSelect } from "./ApiFormatSelect";

interface ProviderFormatFieldProps {
    provider: Pick<Provider, "endpoints" | "id">;
    /** API format of the open endpoint. */
    apiFormat: ApiFormat;
    onChange: (apiFormat: ApiFormat) => void;
}

/**
 * The API format of the open endpoint beside the provider ID: a select for a
 * provider with several endpoints, plain text for the rest.
 */
export function ProviderFormatField({
    provider: { endpoints, id },
    apiFormat,
    onChange,
}: ProviderFormatFieldProps) {
    const { t } = useTranslation();
    const formatId = useId();
    const switchable = endpoints.length > 1;

    return (
        <SettingsField
            label={t("provider.apiFormat")}
            htmlFor={switchable ? formatId : undefined}
        >
            {switchable ? (
                <div className="flex min-w-0 flex-1 flex-col gap-2">
                    <ApiFormatSelect
                        id={formatId}
                        formats={endpoints.map((item) => item.apiFormat)}
                        value={apiFormat}
                        onChange={onChange}
                    />
                    <ProviderId id={id} />
                </div>
            ) : (
                <>
                    <span className="text-small text-text-secondary">
                        {t(API_FORMAT_I18N_KEYS[apiFormat])}
                    </span>
                    <span className="text-text-tertiary">·</span>
                    <ProviderId id={id} />
                </>
            )}
        </SettingsField>
    );
}

function ProviderId({ id }: Pick<Provider, "id">) {
    return (
        <span className="text-small text-text-secondary">
            ID <Badge mono>{id}</Badge>
        </span>
    );
}
