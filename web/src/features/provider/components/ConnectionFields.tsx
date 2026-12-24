import { useId, useState } from "react";
import type { ReactNode } from "react";
import { useTranslation } from "react-i18next";

import type { ApiFormat } from "@/gen/wire/ApiFormat";
import {
    Button,
    ChevronDownIcon,
    ChevronRightIcon,
    Collapsible,
    CollapsibleContent,
    CollapsibleTrigger,
    Input,
    SettingsField,
} from "@/ui";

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

/** API key, base URL, and collapsible endpoint path overrides of a provider. */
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
    const modelsPathId = useId();
    const [pathsOpen, setPathsOpen] = useState(
        values.apiPath !== "" || values.modelsPath !== "",
    );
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
                description={t("provider.baseUrlDesc")}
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
            <div className="py-2">
                <Collapsible
                    open={pathsOpen}
                    onOpenChange={setPathsOpen}
                >
                    <CollapsibleTrigger
                        render={
                            <Button
                                type="button"
                                variant="ghost"
                                size="sm"
                                aria-label={t("provider.customPaths")}
                            />
                        }
                    >
                        {pathsOpen ? (
                            <ChevronDownIcon className="size-3.5 shrink-0" />
                        ) : (
                            <ChevronRightIcon className="size-3.5 shrink-0" />
                        )}
                        <span>{t("provider.customPaths")}</span>
                    </CollapsibleTrigger>
                    <CollapsibleContent>
                        <div className="flex flex-col divide-y divide-border/60 pt-1">
                            <SettingsField
                                label={t("provider.apiPath")}
                                htmlFor={apiPathId}
                                description={
                                    apiFormat === "google-generative-ai"
                                        ? t(
                                              "provider.apiPathDescGoogleGenerativeAi",
                                          )
                                        : t("provider.apiPathDesc")
                                }
                            >
                                <Input
                                    id={apiPathId}
                                    value={values.apiPath}
                                    onChange={(e) =>
                                        onChange({
                                            ...values,
                                            apiPath: e.target.value,
                                        })
                                    }
                                    placeholder={placeholders.apiPath}
                                />
                            </SettingsField>
                            <SettingsField
                                label={t("provider.modelsPath")}
                                htmlFor={modelsPathId}
                                description={t("provider.modelsPathDesc")}
                            >
                                <Input
                                    id={modelsPathId}
                                    value={values.modelsPath}
                                    onChange={(e) =>
                                        onChange({
                                            ...values,
                                            modelsPath: e.target.value,
                                        })
                                    }
                                    placeholder={placeholders.modelsPath}
                                />
                            </SettingsField>
                        </div>
                    </CollapsibleContent>
                </Collapsible>
            </div>
        </>
    );
}
