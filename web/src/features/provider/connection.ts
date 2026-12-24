import type { ApiFormat } from "@/gen/wire/ApiFormat";

import type { ProviderPatch } from "./store";

/** The editable connection settings of a provider. */
export interface ConnectionValues {
    apiKey: string;
    baseUrl: string;
    apiPath: string;
    modelsPath: string;
}

/** Example connection settings of each API format. */
export const CONNECTION_PLACEHOLDERS: Record<
    ApiFormat,
    { baseUrl: string; apiPath: string; modelsPath: string }
> = {
    "openai-chat-completions": {
        baseUrl: "https://api.example.com/v1",
        apiPath: "/chat/completions",
        modelsPath: "/models",
    },
    "openai-responses": {
        baseUrl: "https://api.example.com/v1",
        apiPath: "/responses",
        modelsPath: "/models",
    },
    "anthropic-messages": {
        baseUrl: "https://api.example.com",
        apiPath: "/v1/messages",
        modelsPath: "/v1/models",
    },
    "google-generative-ai": {
        baseUrl: "https://api.example.com",
        apiPath: "/v1beta/models/{model}:…",
        modelsPath: "/v1beta/models",
    },
};

/** The trimmed fields of `values` that differ from `saved`. */
export function connectionPatch(
    values: ConnectionValues,
    saved: ConnectionValues,
): ProviderPatch {
    const patch: ProviderPatch = {};
    const apiKey = values.apiKey.trim();
    if (apiKey !== saved.apiKey) {
        patch.apiKey = apiKey;
    }
    const baseUrl = values.baseUrl.trim();
    if (baseUrl !== saved.baseUrl) {
        patch.baseUrl = baseUrl;
    }
    const apiPath = values.apiPath.trim();
    if (apiPath !== saved.apiPath) {
        patch.apiPath = apiPath;
    }
    const modelsPath = values.modelsPath.trim();
    if (modelsPath !== saved.modelsPath) {
        patch.modelsPath = modelsPath;
    }
    return patch;
}
