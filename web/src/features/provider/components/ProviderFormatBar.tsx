import PlusIcon from "lucide-react/icons/plus";
import type { ReactNode } from "react";
import { useTranslation } from "react-i18next";

import type { ApiFormat } from "@/gen/wire/ApiFormat";
import type { Provider } from "@/gen/wire/Provider";
import { API_FORMAT_SHORT_I18N_KEYS } from "@/i18n/api-format-keys";
import { IconButton } from "@/ui/composites/IconButton";
import {
    DropdownMenu,
    DropdownMenuContent,
    DropdownMenuItem,
    DropdownMenuTrigger,
} from "@/ui/primitives/dropdown-menu";
import { StatusDot } from "@/ui/primitives/status-dot";
import { Tabs, TabsList, TabsPanel, TabsTab } from "@/ui/primitives/tabs";

import { API_FORMAT_I18N_KEYS, API_FORMATS } from "../api-format";

interface ProviderFormatBarProps {
    provider: Pick<Provider, "builtin" | "endpoints">;
    /** API format of the open endpoint. */
    apiFormat: ApiFormat;
    /** Whether the user just added `apiFormat`. */
    entering: boolean;
    onSelect: (apiFormat: ApiFormat) => void;
    onAdd: (apiFormat: ApiFormat) => void;
    /** Settings of the open endpoint. */
    children: ReactNode;
}

/**
 * One tab per API format above the settings of the open endpoint. A custom
 * provider also offers the formats it lacks, and a predefined one with a single
 * format shows its settings alone.
 */
export function ProviderFormatBar({
    provider: { builtin, endpoints },
    apiFormat,
    entering,
    onSelect,
    onAdd,
    children,
}: ProviderFormatBarProps) {
    const { t } = useTranslation();
    if (builtin && endpoints.length === 1) {
        return children;
    }
    const remainingFormats = builtin
        ? []
        : API_FORMATS.filter((format) =>
              endpoints.every((endpoint) => endpoint.apiFormat !== format),
          );

    return (
        <Tabs
            value={apiFormat}
            onValueChange={(format: ApiFormat) => onSelect(format)}
        >
            <div className="flex flex-col gap-4">
                <div className="flex min-w-0 items-center gap-2">
                    <TabsList aria-label={t("provider.apiFormat")}>
                        {endpoints.map((endpoint) => (
                            <TabsTab
                                key={endpoint.apiFormat}
                                value={endpoint.apiFormat}
                                entering={
                                    entering && endpoint.apiFormat === apiFormat
                                }
                            >
                                <StatusDot
                                    tone={endpoint.enabled ? "on" : "off"}
                                />
                                {t(
                                    API_FORMAT_SHORT_I18N_KEYS[
                                        endpoint.apiFormat
                                    ],
                                )}
                            </TabsTab>
                        ))}
                    </TabsList>
                    {remainingFormats.length > 0 && (
                        <DropdownMenu>
                            <DropdownMenuTrigger
                                render={
                                    <IconButton
                                        label={t("provider.addFormat")}
                                        variant="outline"
                                    >
                                        <PlusIcon />
                                    </IconButton>
                                }
                            />
                            <DropdownMenuContent className="w-60">
                                {remainingFormats.map((format) => (
                                    <DropdownMenuItem
                                        key={format}
                                        onClick={() => onAdd(format)}
                                    >
                                        {t(API_FORMAT_I18N_KEYS[format])}
                                    </DropdownMenuItem>
                                ))}
                            </DropdownMenuContent>
                        </DropdownMenu>
                    )}
                </div>
                <TabsPanel value={apiFormat}>{children}</TabsPanel>
            </div>
        </Tabs>
    );
}
