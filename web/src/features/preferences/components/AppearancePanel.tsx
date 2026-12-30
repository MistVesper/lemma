import { useTheme } from "next-themes";
import { useEffect, useRef, useState } from "react";
import { useTranslation } from "react-i18next";

import { Select } from "@/ui/composites/Select";
import { SettingsField } from "@/ui/composites/SettingsField";
import { SettingsPage } from "@/ui/composites/SettingsPage";
import { SettingsSection } from "@/ui/composites/SettingsSection";

import { languagePreference, setLanguagePreference } from "../language";
import type { LanguagePreference } from "../language";
import { DEFAULT_THEME, isThemePreference } from "../theme";
import type { ThemePreference } from "../theme";
import { ThemePreviewTiles } from "./ThemePreviewTiles";

/** The appearance settings page: the theme and the interface language. */
export function AppearancePanel() {
    const { t } = useTranslation();
    const { theme, setTheme } = useTheme();
    const transitionFrameRef = useRef<number | undefined>(undefined);
    const transitionTokenRef = useRef(0);
    const [language, setLanguage] = useState(languagePreference);
    const languages: { value: LanguagePreference; label: string }[] = [
        { value: "system", label: t("language.system") },
        { value: "zh", label: t("language.chinese") },
        { value: "en", label: t("language.english") },
    ];

    useEffect(
        () => () => {
            transitionTokenRef.current += 1;
            if (transitionFrameRef.current !== undefined) {
                window.cancelAnimationFrame(transitionFrameRef.current);
            }
            document.documentElement.classList.remove("theme-transition");
        },
        [],
    );

    const handleThemeChange = (next: ThemePreference) => {
        const token = transitionTokenRef.current + 1;
        transitionTokenRef.current = token;
        if (transitionFrameRef.current !== undefined) {
            window.cancelAnimationFrame(transitionFrameRef.current);
        }
        document.documentElement.classList.add("theme-transition");
        setTheme(next);
        transitionFrameRef.current = window.requestAnimationFrame(() => {
            transitionFrameRef.current = undefined;
            if (transitionTokenRef.current !== token) {
                return;
            }
            const animations = document.documentElement.getAnimations({
                subtree: true,
            });
            if (animations.length === 0) {
                document.documentElement.classList.remove("theme-transition");
                return;
            }
            void waitForThemeTransition(animations, token);
        });
    };

    const waitForThemeTransition = async (
        animations: readonly Animation[],
        token: number,
    ) => {
        await Promise.allSettled(
            animations.map((animation) => animation.finished),
        );
        if (transitionTokenRef.current === token) {
            document.documentElement.classList.remove("theme-transition");
        }
    };

    const handleLanguageChange = (next: LanguagePreference) => {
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
                        aria-label={t("settings.languageLabel")}
                        items={languages}
                        value={language}
                        onValueChange={handleLanguageChange}
                    />
                </SettingsField>
            </SettingsSection>
        </SettingsPage>
    );
}
