import Trash2Icon from "lucide-react/icons/trash";
import { useTranslation } from "react-i18next";

import type { ProviderEndpoint } from "@/gen/wire/ProviderEndpoint";
import { Badge } from "@/ui/primitives/badge";
import { Button } from "@/ui/primitives/button";
import { Surface } from "@/ui/primitives/surface";
import { Switch } from "@/ui/primitives/switch";

import { API_FORMAT_I18N_KEYS } from "../api-format";

interface EndpointStripProps {
    endpoint: Pick<ProviderEndpoint, "apiFormat" | "enabled" | "id">;
    toggleDisabled: boolean;
    onToggleEnabled: (enabled: boolean) => void;
    /** Absent on an endpoint its provider keeps. */
    onRemove: (() => void) | undefined;
}

/** API format and ID of the open endpoint with its removal and its switch. */
export function EndpointStrip({
    endpoint: { apiFormat, enabled, id },
    toggleDisabled,
    onToggleEnabled,
    onRemove,
}: EndpointStripProps) {
    const { t } = useTranslation();
    return (
        <Surface variant="strip">
            <div className="flex flex-wrap items-center justify-between gap-x-4 gap-y-2">
                <div className="flex min-w-0 flex-wrap items-center gap-2">
                    <span className="text-body font-medium">
                        {t(API_FORMAT_I18N_KEYS[apiFormat])}
                    </span>
                    <Badge mono>{id}</Badge>
                </div>
                <div className="ml-auto flex items-center gap-2">
                    {onRemove !== undefined && (
                        <Button
                            type="button"
                            variant="destructive"
                            size="sm"
                            onClick={onRemove}
                        >
                            <Trash2Icon />
                            {t("provider.removeFormat")}
                        </Button>
                    )}
                    <span className="text-small text-text-secondary">
                        {enabled
                            ? t("provider.statusEnabled")
                            : t("provider.statusDisabled")}
                    </span>
                    <Switch
                        checked={enabled}
                        disabled={toggleDisabled}
                        onCheckedChange={onToggleEnabled}
                        aria-label={t("provider.enableProvider")}
                    />
                </div>
            </div>
        </Surface>
    );
}
