import { useTheme } from "next-themes";
import { useEffect, useRef, useState } from "react";
import { useTranslation } from "react-i18next";

import { SettingsField } from "@/ui/composites/SettingsField";
import { SettingsPage } from "@/ui/composites/SettingsPage";
import { SettingsSection } from "@/ui/composites/SettingsSection";
import {
    Select,
    SelectContent,
    SelectItem,
    SelectTrigger,
    SelectValue,
} from "@/ui/primitives/select";

import { languagePreference, setLanguagePreference } from "../language";
import type { LanguagePreference } from "../language";
import { DEFAULT_THEME, isThemePreference } from "../theme";
import type { ThemePreference } from "../theme";
import { ThemePreviewTiles } from "./ThemePreviewTiles";

/** The appearance settings page: the theme and the interface language. */
export function AppearancePanel() {
    const { t } = useTranslation();
    const { theme, setTheme } = useTheme();
    const transitionTimerRef = useRef<number | undefined>(undefined);
    const [language, setLanguage] = useState(languagePreference);
    const languages: { value: LanguagePreference; label: string }[] = [
        { value: "system", label: t("language.system") },
        { value: "zh", label: t("language.chinese") },
        { value: "en", label: t("language.english") },
    ];

    useEffect(
        () => () => {
            window.clearTimeout(transitionTimerRef.current);
            document.documentElement.classList.remove("theme-transition");
        },
        [],
    );

    const handleThemeChange = (next: ThemePreference) => {
        window.clearTimeout(transitionTimerRef.current);
        document.documentElement.classList.add("theme-transition");
        setTheme(next);
        transitionTimerRef.current = window.setTimeout(() => {
            document.documentElement.classList.remove("theme-transition");
        }, 220);
    };

    const handleLanguageChange = (next: LanguagePreference | null) => {
        if (next === null) {
            return;
        }
        setLanguage(next);
        void setLanguagePreference(next);
    };

    return (
        <SettingsPage title={t("settings.appearance")}>
            <SettingsSection layout="stacked">
                <SettingsField label={t("settings.themeLabel")}>
                    <ThemePreviewTiles
                        value={isThemePreference(theme) ? theme : DEFAULT_THEME}
                        onValueChange={handleThemeChange}
                    />
                </SettingsField>
                <SettingsField label={t("settings.languageLabel")}>
                    <Select
                        items={languages}
                        value={language}
                        onValueChange={handleLanguageChange}
                    >
                        <SelectTrigger aria-label={t("settings.languageLabel")}>
                            <SelectValue />
                        </SelectTrigger>
                        <SelectContent>
                            {languages.map(({ value, label }) => (
                                <SelectItem
                                    key={value}
                                    value={value}
                                >
                                    {label}
                                </SelectItem>
                            ))}
                        </SelectContent>
                    </Select>
                </SettingsField>
            </SettingsSection>
        </SettingsPage>
    );
}
