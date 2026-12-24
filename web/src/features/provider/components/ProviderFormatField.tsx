import { useId } from "react";
import type { ReactNode } from "react";
import { useTranslation } from "react-i18next";

import type { ApiFormat } from "@/gen/wire/ApiFormat";
import { SettingsField } from "@/ui";

import { API_FORMAT_I18N_KEYS } from "../api-format";
import type { Provider } from "../store";
import { ApiFormatSelect } from "./ApiFormatSelect";

interface ProviderFormatFieldProps {
    provider: Pick<Provider, "apiFormat" | "formats" | "identifier">;
    error: ReactNode | undefined;
    onChange: (apiFormat: ApiFormat) => void;
}

/**
 * The API format of a saved provider beside its ID: a select for a provider
 * with several formats, plain text for the rest.
 */
export function ProviderFormatField({
    provider: { apiFormat, formats, identifier },
    error,
    onChange,
}: ProviderFormatFieldProps) {
    const { t } = useTranslation();
    const formatId = useId();
    const switchable = formats.length > 1;

    return (
        <SettingsField
            label={t("provider.apiFormat")}
            htmlFor={switchable ? formatId : undefined}
            description={
                switchable
                    ? t("provider.apiFormatSwitchDesc")
                    : t("provider.apiFormatDesc")
            }
            error={error}
        >
            {switchable ? (
                <div className="flex min-w-0 flex-1 flex-col gap-1.5">
                    <ApiFormatSelect
                        id={formatId}
                        formats={formats}
                        value={apiFormat}
                        onChange={onChange}
                    />
                    <ProviderId identifier={identifier} />
                </div>
            ) : (
                <>
                    <span className="text-small text-muted-foreground">
                        {t(API_FORMAT_I18N_KEYS[apiFormat])}
                    </span>
                    <span className="text-subtle-foreground">·</span>
                    <ProviderId identifier={identifier} />
                </>
            )}
        </SettingsField>
    );
}

function ProviderId({ identifier }: Pick<Provider, "identifier">) {
    return (
        <span className="text-small text-muted-foreground">
            ID{" "}
            <code className="font-mono text-small text-foreground">
                {identifier}
            </code>
        </span>
    );
}
