import type { ApiFormat } from "@/gen/wire/ApiFormat";
import type { ProviderEndpoint } from "@/gen/wire/ProviderEndpoint";

import type { EndpointPatch } from "./store";

/** The editable connection settings of an endpoint. */
export interface ConnectionValues {
    apiKey: string;
    baseUrl: string;
    apiPath: string;
}

/** Example connection settings of each API format. */
export const CONNECTION_PLACEHOLDERS: Record<
    ApiFormat,
    { baseUrl: string; apiPath: string }
> = {
    "openai-chat-completions": {
        baseUrl: "https://api.example.com/v1",
        apiPath: "/chat/completions",
    },
    "openai-responses": {
        baseUrl: "https://api.example.com/v1",
        apiPath: "/responses",
    },
    "anthropic-messages": {
        baseUrl: "https://api.example.com",
        apiPath: "/v1/messages",
    },
    "google-generative-ai": {
        baseUrl: "https://api.example.com",
        apiPath: "/v1beta/models/{model}:…",
    },
};

/** The connection settings that an endpoint stores. */
export function connectionOf({
    apiKey,
    baseUrl,
    apiPath,
}: ProviderEndpoint): ConnectionValues {
    return { apiKey, baseUrl, apiPath };
}

const CONNECTION_FIELDS = [
    "apiKey",
    "baseUrl",
    "apiPath",
] as const satisfies readonly (keyof ConnectionValues)[];

/** The fields of `values` that differ from those of `others`. */
export function changedFields(
    values: Partial<ConnectionValues>,
    others: Partial<ConnectionValues>,
): Partial<ConnectionValues> {
    const changed: Partial<ConnectionValues> = {};
    for (const field of CONNECTION_FIELDS) {
        const value = values[field];
        if (value !== undefined && value !== others[field]) {
            changed[field] = value;
        }
    }
    return changed;
}

/** The trimmed fields of `values` that differ from `saved`. */
export function connectionPatch(
    values: ConnectionValues,
    saved: ConnectionValues,
): EndpointPatch {
    const patch: EndpointPatch = {};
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
    return patch;
}
