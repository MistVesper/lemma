import i18n from "i18next";
import LanguageDetector from "i18next-browser-languagedetector";
import { initReactI18next } from "react-i18next";

import en from "./locales/en.json";
import zh from "./locales/zh.json";

export const LANGUAGE_STORAGE_KEY = "lemma.lang";

export type InterfaceLanguage = "zh" | "en";

/** The language the user chose, or `undefined` while following the system. */
export function chosenLanguage(): InterfaceLanguage | undefined {
    const stored = localStorage.getItem(LANGUAGE_STORAGE_KEY);
    return stored === "zh" || stored === "en" ? stored : undefined;
}

/** The interface language matching the browser or operating system. */
export function systemLanguage(): InterfaceLanguage {
    return navigator.language.startsWith("zh") ? "zh" : "en";
}

function syncDocumentLang(language: string): void {
    document.documentElement.lang = language.startsWith("zh") ? "zh-CN" : "en";
}

i18n.on("languageChanged", syncDocumentLang);

const detector = new LanguageDetector();
detector.addDetector({
    name: "preference",
    lookup: () => chosenLanguage() ?? systemLanguage(),
});

void i18n
    .use(detector)
    .use(initReactI18next)
    .init({
        resources: { en: { translation: en }, zh: { translation: zh } },
        fallbackLng: "en",
        interpolation: { escapeValue: false },
        detection: { order: ["preference"], caches: [] },
    });

syncDocumentLang(i18n.language);

export { i18n };
