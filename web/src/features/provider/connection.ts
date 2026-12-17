import { ApiFormat, knownApiFormat } from "./api-format";
import type { KnownApiFormat } from "./api-format";
import type { ProviderPatch } from "./store";

/** The editable connection settings of a provider. */
export interface ConnectionValues {
    apiKey: string;
    baseUrl: string;
    apiPath: string;
    modelsPath: string;
}

const CONNECTION_PLACEHOLDERS: Record<
    KnownApiFormat,
    { baseUrl: string; apiPath: string; modelsPath: string }
> = {
    [ApiFormat.OPENAI]: {
        baseUrl: "https://api.example.com/v1",
        apiPath: "/chat/completions",
        modelsPath: "/models",
    },
    [ApiFormat.OPENAI_RESPONSES]: {
        baseUrl: "https://api.example.com/v1",
        apiPath: "/responses",
        modelsPath: "/models",
    },
    [ApiFormat.ANTHROPIC]: {
        baseUrl: "https://api.example.com",
        apiPath: "/v1/messages",
        modelsPath: "/v1/models",
    },
    [ApiFormat.GEMINI]: {
        baseUrl: "https://api.example.com",
        apiPath: "/v1beta/models/{model}:…",
        modelsPath: "/v1beta/models",
    },
};

/** Returns connection placeholders for a wire `ApiFormat`. */
export function connectionPlaceholders(format: ApiFormat): {
    baseUrl: string;
    apiPath: string;
    modelsPath: string;
} {
    return CONNECTION_PLACEHOLDERS[knownApiFormat(format)];
}

/** Whether a base URL names an HTTP or HTTPS endpoint. */
export function isBaseUrlValid(baseUrl: string): boolean {
    return /^https?:\/\/\S+$/u.test(baseUrl.trim());
}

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
