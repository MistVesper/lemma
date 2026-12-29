import { useId } from "react";
import { useTranslation } from "react-i18next";

import { cn } from "@/ui/lib/cn";

import type { ThemePreference } from "../theme";

const OPTIONS = [
    { value: "light", label: "theme.light" },
    { value: "dark", label: "theme.dark" },
    { value: "system", label: "theme.system" },
] as const;

function PreviewSurface({ theme }: { theme: "light" | "dark" }) {
    return (
        <span
            data-theme-preview={theme}
            className="flex size-full overflow-hidden bg-canvas text-text"
        >
            <span className="flex w-6 shrink-0 flex-col gap-1 border-r border-border bg-surface-low p-1.5">
                <span className="h-1 w-full rounded-full bg-brand" />
                <span className="h-1 w-3/4 rounded-full bg-text-secondary/30" />
                <span className="h-1 w-4/5 rounded-full bg-text-secondary/20" />
            </span>
            <span className="flex flex-1 flex-col gap-1.5 p-2">
                <span className="h-1.5 w-8 rounded-full bg-text/25" />
                <span className="h-1 w-full rounded-full bg-text-secondary/25" />
                <span className="h-1 w-3/4 rounded-full bg-text-secondary/20" />
            </span>
        </span>
    );
}

/**
 * The theme choice as a group of three radio tiles, up to 92×58px each,
 * previewing the light, dark, and system appearance.
 */
export function ThemePreviewTiles({
    value,
    onValueChange,
}: {
    value: ThemePreference;
    onValueChange: (value: ThemePreference) => void;
}) {
    const { t } = useTranslation();
    const name = useId();

    return (
        <fieldset className="flex w-full min-w-0 gap-2">
            <legend className="sr-only">{t("settings.themeLabel")}</legend>
            {OPTIONS.map((option) => {
                const checked = value === option.value;
                return (
                    <label
                        key={option.value}
                        className="group flex max-w-23 min-w-0 flex-1 cursor-pointer flex-col gap-2"
                    >
                        <input
                            type="radio"
                            name={name}
                            value={option.value}
                            checked={checked}
                            onChange={() => onValueChange(option.value)}
                            className="peer sr-only"
                        />
                        <span
                            aria-hidden="true"
                            className={cn(
                                "relative flex h-14.5 overflow-hidden rounded-md transition-shadow duration-fast peer-focus-visible:outline-2 peer-focus-visible:outline-offset-3 peer-focus-visible:outline-text",
                                checked
                                    ? "ring-2 ring-text"
                                    : "ring-1 ring-outline group-hover:ring-text-secondary",
                            )}
                        >
                            {option.value === "system" ? (
                                <>
                                    <span className="h-full w-1/2 overflow-hidden">
                                        <PreviewSurface theme="light" />
                                    </span>
                                    <span className="h-full w-1/2 overflow-hidden border-l border-border">
                                        <PreviewSurface theme="dark" />
                                    </span>
                                </>
                            ) : (
                                <PreviewSurface theme={option.value} />
                            )}
                        </span>
                        <span
                            className={cn(
                                "text-small",
                                checked
                                    ? "font-medium text-text"
                                    : "text-text-secondary",
                            )}
                        >
                            {t(option.label)}
                        </span>
                    </label>
                );
            })}
        </fieldset>
    );
}
