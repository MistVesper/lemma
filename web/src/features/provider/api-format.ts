import type { ParseKeys } from "i18next";

import type { ApiFormat } from "@/gen/wire/ApiFormat";

/** Every API format in the canonical order of the engine. */
export const API_FORMATS: readonly ApiFormat[] = [
    "openai-responses",
    "openai-chat-completions",
    "anthropic-messages",
    "google-generative-ai",
];

export const API_FORMAT_I18N_KEYS: Record<ApiFormat, ParseKeys> = {
    "openai-responses": "provider.apiFormatOpenaiResponses",
    "openai-chat-completions": "provider.apiFormatOpenaiChatCompletions",
    "anthropic-messages": "provider.apiFormatAnthropicMessages",
    "google-generative-ai": "provider.apiFormatGoogleGenerativeAi",
};

/** Names for tabs, badges, and group headers beside the provider name. */
export const API_FORMAT_SHORT_I18N_KEYS: Record<ApiFormat, ParseKeys> = {
    "openai-responses": "provider.apiFormatShortOpenaiResponses",
    "openai-chat-completions": "provider.apiFormatShortOpenaiChatCompletions",
    "anthropic-messages": "provider.apiFormatShortAnthropicMessages",
    "google-generative-ai": "provider.apiFormatShortGoogleGenerativeAi",
};
