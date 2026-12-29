import type { ReactNode } from "react";
import { useTranslation } from "react-i18next";

import type { Environment } from "@/gen/wire/Environment";
import { SettingsSection } from "@/ui/composites/SettingsSection";
import {
    Select,
    SelectContent,
    SelectItem,
    SelectTrigger,
    SelectValue,
} from "@/ui/primitives/select";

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
                items={items}
                value={value}
                disabled={available.length <= 1}
                onValueChange={(next) => {
                    if (next !== null) {
                        onChange(next);
                    }
                }}
            >
                <SelectTrigger
                    className="w-full"
                    aria-label={t("environment.shellTitle")}
                    aria-invalid={error !== undefined}
                >
                    <SelectValue />
                </SelectTrigger>
                <SelectContent>
                    {items.map((item) => (
                        <SelectItem
                            key={item.value}
                            value={item.value}
                        >
                            {item.label}
                        </SelectItem>
                    ))}
                </SelectContent>
            </Select>
        </SettingsSection>
    );
}
