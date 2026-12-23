import type { ParseKeys } from "i18next";

import type { ApiFormat } from "@/gen/wire/ApiFormat";

export const API_FORMATS: readonly ApiFormat[] = [
    "openai",
    "openai_responses",
    "anthropic",
    "gemini",
];

export const API_FORMAT_I18N_KEYS: Record<ApiFormat, ParseKeys> = {
    openai: "provider.apiFormatOpenai",
    openai_responses: "provider.apiFormatOpenaiResponses",
    anthropic: "provider.apiFormatAnthropic",
    gemini: "provider.apiFormatGemini",
};
