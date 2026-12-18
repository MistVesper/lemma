import type { ParseKeys } from "i18next";

import { ApiFormat } from "@/gen/lemma/v1/provider_pb";

export { ApiFormat };

export type KnownApiFormat =
    | ApiFormat.OPENAI
    | ApiFormat.OPENAI_RESPONSES
    | ApiFormat.ANTHROPIC
    | ApiFormat.GEMINI;

export const API_FORMATS: readonly KnownApiFormat[] = [
    ApiFormat.OPENAI,
    ApiFormat.OPENAI_RESPONSES,
    ApiFormat.ANTHROPIC,
    ApiFormat.GEMINI,
];

export const API_FORMAT_I18N_KEYS: Record<KnownApiFormat, ParseKeys> = {
    [ApiFormat.OPENAI]: "provider.apiFormatOpenai",
    [ApiFormat.OPENAI_RESPONSES]: "provider.apiFormatOpenaiResponses",
    [ApiFormat.ANTHROPIC]: "provider.apiFormatAnthropic",
    [ApiFormat.GEMINI]: "provider.apiFormatGemini",
};

/** Narrows a wire `ApiFormat` enum value to a known supported format. */
export function knownApiFormat(format: ApiFormat): KnownApiFormat {
    switch (format) {
        case ApiFormat.OPENAI_RESPONSES:
        case ApiFormat.ANTHROPIC:
        case ApiFormat.GEMINI:
            return format;
        default:
            return ApiFormat.OPENAI;
    }
}
