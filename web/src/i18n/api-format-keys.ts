import type { ParseKeys } from "i18next";

import type { ApiFormat } from "@/gen/wire/ApiFormat";

/** Names for tabs, badges, and group headers beside the provider name. */
export const API_FORMAT_SHORT_I18N_KEYS: Record<ApiFormat, ParseKeys> = {
    "openai-responses": "provider.apiFormatShortOpenaiResponses",
    "openai-chat-completions": "provider.apiFormatShortOpenaiChatCompletions",
    "anthropic-messages": "provider.apiFormatShortAnthropicMessages",
    "google-generative-ai": "provider.apiFormatShortGoogleGenerativeAi",
};
