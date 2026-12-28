import { afterEach, beforeEach, expect, it, vi } from "vitest";

import { i18n } from "@/i18n";

import { languagePreference, setLanguagePreference } from "./language";

async function startWith(
    stored: string | null,
    system: string,
): Promise<string> {
    if (stored !== null) {
        localStorage.setItem("lemma.lang", stored);
    }
    vi.spyOn(navigator, "language", "get").mockReturnValue(system);
    vi.resetModules();
    const started = await import("@/i18n");
    return started.i18n.language;
}

beforeEach(() => {
    localStorage.clear();
});

afterEach(async () => {
    vi.restoreAllMocks();
    localStorage.clear();
    await i18n.changeLanguage("en");
});

it.each([
    { stored: null, system: "zh-TW", language: "zh" },
    { stored: null, system: "fr-FR", language: "en" },
    { stored: "en", system: "zh-CN", language: "en" },
    { stored: "zh", system: "en-US", language: "zh" },
    { stored: "zh-CN", system: "en-US", language: "en" },
])(
    "starts in $language with $stored stored on a $system system",
    async ({ stored, system, language }) => {
        expect(await startWith(stored, system)).toBe(language);
        expect(localStorage.getItem("lemma.lang")).toBe(stored);
    },
);

it("treats a stored value other than zh and en as following the system", () => {
    localStorage.setItem("lemma.lang", "en-US");
    expect(languagePreference()).toBe("system");
});

it("returns to the system language when the choice is cleared", async () => {
    vi.spyOn(navigator, "language", "get").mockReturnValue("zh-CN");

    await setLanguagePreference("en");
    expect(languagePreference()).toBe("en");
    expect(i18n.language).toBe("en");

    await setLanguagePreference("system");
    expect(languagePreference()).toBe("system");
    expect(i18n.language).toBe("zh");
});
