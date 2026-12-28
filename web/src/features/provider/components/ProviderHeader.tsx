import type { ReactNode } from "react";
import { useTranslation } from "react-i18next";

import { SettingsPage, Switch } from "@/ui";

interface ProviderHeaderProps {
    index?: ReactNode;
    name: string;
    enabled: boolean;
    toggleDisabled: boolean;
    onToggleEnabled: (enabled: boolean) => void;
    resetAction: ReactNode;
    children: ReactNode;
}

export function ProviderHeader({
    index,
    name,
    enabled,
    toggleDisabled,
    onToggleEnabled,
    resetAction,
    children,
}: ProviderHeaderProps) {
    const { t } = useTranslation();
    return (
        <SettingsPage
            index={index}
            title={name}
            actions={
                <>
                    {resetAction}
                    <Switch
                        checked={enabled}
                        disabled={toggleDisabled}
                        onCheckedChange={onToggleEnabled}
                        aria-label={t("provider.enableProvider")}
                    />
                </>
            }
        >
            {children}
        </SettingsPage>
    );
}
