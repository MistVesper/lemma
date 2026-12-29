import type { ReactNode } from "react";
import { useTranslation } from "react-i18next";

import type { Environment } from "@/gen/wire/Environment";
import { Select } from "@/ui/composites/Select";
import { SettingsSection } from "@/ui/composites/SettingsSection";

interface ShellSectionProps {
    /** Installed shells; the engine picks the first one unless told otherwise. */
    available: Environment["availableShells"];
    /** Id of the chosen shell; empty lets the engine pick one. */
    value: string;
    /** Why the engine refused the shell, if it did. */
    error: ReactNode | undefined;
    onChange: (shell: string) => void;
}

/** The shell that runs commands, fixed when the host has only one. */
export function ShellSection({
    available,
    value,
    error,
    onChange,
}: ShellSectionProps) {
    const { t } = useTranslation();
    const items = [
        {
            value: "",
            label: t("environment.shellAuto", {
                name: available[0]?.label ?? "",
            }),
        },
        ...available.map(({ id, label }) => ({ value: id, label })),
    ];
    return (
        <SettingsSection
            title={t("environment.shellTitle")}
            error={error}
        >
            <Select
                aria-label={t("environment.shellTitle")}
                items={items}
                value={value}
                width="full"
                disabled={available.length <= 1}
                aria-invalid={error !== undefined}
                onValueChange={onChange}
            />
        </SettingsSection>
    );
}
