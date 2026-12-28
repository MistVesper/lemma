import {
    chosenLanguage,
    i18n,
    LANGUAGE_STORAGE_KEY,
    systemLanguage,
} from "@/i18n";
import type { InterfaceLanguage } from "@/i18n";

export type LanguagePreference = "system" | InterfaceLanguage;

export function languagePreference(): LanguagePreference {
    return chosenLanguage() ?? "system";
}

/** Stores `next`, or clears the stored choice for `"system"`, and applies it. */
export async function setLanguagePreference(
    next: LanguagePreference,
): Promise<void> {
    if (next === "system") {
        localStorage.removeItem(LANGUAGE_STORAGE_KEY);
        await i18n.changeLanguage(systemLanguage());
        return;
    }
    localStorage.setItem(LANGUAGE_STORAGE_KEY, next);
    await i18n.changeLanguage(next);
}
