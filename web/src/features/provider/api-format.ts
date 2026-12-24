import type { ParseKeys } from "i18next";

import type { ApiFormat } from "@/gen/wire/ApiFormat";

export const API_FORMATS: readonly ApiFormat[] = [
    "openai-chat-completions",
    "openai-responses",
    "anthropic-messages",
    "google-generative-ai",
];

export const API_FORMAT_I18N_KEYS: Record<ApiFormat, ParseKeys> = {
    "openai-chat-completions": "provider.apiFormatOpenaiChatCompletions",
    "openai-responses": "provider.apiFormatOpenaiResponses",
    "anthropic-messages": "provider.apiFormatAnthropicMessages",
    "google-generative-ai": "provider.apiFormatGoogleGenerativeAi",
};
