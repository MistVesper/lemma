import { create } from "@bufbuild/protobuf";
import { describe, expect, it } from "vitest";

import { RequestOptionsSchema, WebSearchMode } from "@/gen/lemma/v1/agent_pb";
import {
    AnthropicCacheTtl,
    AnthropicFeaturesSchema,
    AnthropicOptionsSchema,
} from "@/gen/lemma/v1/anthropic_pb";
import { GeminiFeaturesSchema } from "@/gen/lemma/v1/gemini_pb";
import {
    OpenaiChatFeaturesSchema,
    OpenaiPromptCacheMode,
    OpenaiPromptCacheTtl,
    OpenaiReasoningEffort,
    OpenaiSearchContextSize,
    OpenaiThinkingType,
    OpenaiWebSearchOptionsSchema,
} from "@/gen/lemma/v1/openai_chat_pb";
import { OpenaiResponsesFeaturesSchema } from "@/gen/lemma/v1/openai_responses_pb";

import { buildRequestOptions, requestParams } from "./request-params";
import type { ParamState } from "./request-params";
import type { ModelFeatures } from "./store";

const chat: ModelFeatures = {
    case: "openaiChat",
    value: create(OpenaiChatFeaturesSchema, {
        tools: true,
        reasoningEffort: {
            values: [
                OpenaiReasoningEffort.LOW,
                OpenaiReasoningEffort.MEDIUM,
                OpenaiReasoningEffort.HIGH,
            ],
            defaultValue: OpenaiReasoningEffort.MEDIUM,
        },
        thinking: { types: [] },
        webSearchOptions: {
            contextSizes: [
                OpenaiSearchContextSize.LOW,
                OpenaiSearchContextSize.MEDIUM,
            ],
            defaultContextSize: OpenaiSearchContextSize.MEDIUM,
        },
        maxCompletionTokens: { max: 16384 },
        maxTokens: { max: 0 },
        promptCacheOptions: {
            ttls: [OpenaiPromptCacheTtl.OPENAI_PROMPT_CACHE_TTL_30M],
            defaultValue: { mode: OpenaiPromptCacheMode.EXPLICIT },
        },
        temperature: { min: 0, max: 2 },
        topK: { min: 1, max: 100 },
        stop: { maxSequences: 4 },
        stream: { defaultValue: true },
        store: {},
    }),
};

const claude: ModelFeatures = {
    case: "anthropic",
    value: create(AnthropicFeaturesSchema, {
        webSearch: { maxUsesLimit: 5, defaultMaxUses: 3 },
        cacheControl: {
            ttls: [
                AnthropicCacheTtl.ANTHROPIC_CACHE_TTL_5M,
                AnthropicCacheTtl.ANTHROPIC_CACHE_TTL_1H,
            ],
            defaultValue: { ttl: AnthropicCacheTtl.ANTHROPIC_CACHE_TTL_1H },
        },
    }),
};

const statesOf = (
    features: ModelFeatures,
    stored: Record<string, ParamState> = {},
) =>
    Object.fromEntries(
        requestParams(features, stored).map(({ name, state }) => [name, state]),
    );

describe("requestParams", () => {
    it("starts mounted parameters from the model defaults and skips flags and unmounted features", () => {
        expect(statesOf(chat)).toEqual({
            reasoningEffort: {
                kind: "number",
                on: true,
                value: OpenaiReasoningEffort.MEDIUM,
            },
            thinking: {
                kind: "number",
                on: false,
                value: OpenaiThinkingType.ENABLED,
            },
            webSearchOptions: {
                kind: "number",
                on: true,
                value: OpenaiSearchContextSize.MEDIUM,
            },
            maxCompletionTokens: { kind: "number", on: false, value: 16384 },
            maxTokens: { kind: "number", on: false, value: 32768 },
            promptCacheOptions: {
                kind: "cache",
                on: true,
                mode: OpenaiPromptCacheMode.EXPLICIT,
                ttl: undefined,
            },
            temperature: { kind: "number", on: false, value: 1 },
            topK: { kind: "number", on: false, value: 40 },
            stop: { kind: "list", on: false, value: [] },
            stream: { kind: "bool", on: true, value: true },
            store: { kind: "bool", on: false, value: true },
        });
        expect(statesOf(claude)).toEqual({
            webSearch: { kind: "number", on: true, value: 3 },
            cacheControl: {
                kind: "cache",
                on: true,
                mode: undefined,
                ttl: AnthropicCacheTtl.ANTHROPIC_CACHE_TTL_1H,
            },
        });
    });

    it("fits stored session states to the current model declaration", () => {
        const states = statesOf(chat, {
            reasoningEffort: {
                kind: "number",
                on: true,
                value: OpenaiReasoningEffort.XHIGH,
            },
            thinking: {
                kind: "number",
                on: true,
                value: OpenaiThinkingType.DISABLED,
            },
            maxCompletionTokens: { kind: "number", on: true, value: 99999 },
            maxTokens: { kind: "number", on: true, value: 99999 },
            promptCacheOptions: {
                kind: "cache",
                on: false,
                mode: OpenaiPromptCacheMode.IMPLICIT,
                ttl: 99,
            },
            temperature: { kind: "number", on: true, value: 5 },
            topK: { kind: "number", on: true, value: 40.6 },
            stop: { kind: "list", on: true, value: ["a", "b", "c", "d", "e"] },
            stream: { kind: "bool", on: false, value: false },
            store: { kind: "number", on: true, value: 3 },
        });

        expect(states).toMatchObject({
            reasoningEffort: { on: true, value: OpenaiReasoningEffort.LOW },
            thinking: { on: true, value: OpenaiThinkingType.DISABLED },
            maxCompletionTokens: { value: 16384 },
            maxTokens: { value: 99999 },
            promptCacheOptions: {
                on: false,
                mode: OpenaiPromptCacheMode.IMPLICIT,
                ttl: undefined,
            },
            temperature: { value: 2 },
            topK: { value: 41 },
            stop: { on: true, value: ["a", "b", "c", "d"] },
            stream: { kind: "bool", on: false, value: false },
            store: { kind: "bool", on: true, value: true },
        });
    });

    it("caps stop strings at the catalog limit when the model declares none", () => {
        const uncapped: ModelFeatures = {
            case: "openaiChat",
            value: create(OpenaiChatFeaturesSchema, { stop: {} }),
        };

        expect(
            statesOf(uncapped, {
                stop: {
                    kind: "list",
                    on: true,
                    value: ["a", "b", "c", "d", "e"],
                },
            }),
        ).toEqual({
            stop: { kind: "list", on: true, value: ["a", "b", "c", "d"] },
        });
    });

    it("fits Anthropic web search uses and cache TTLs, and Gemini seeds", () => {
        const unlimited: ModelFeatures = {
            case: "anthropic",
            value: create(AnthropicFeaturesSchema, {
                webSearch: {},
                cacheControl: { ttls: [] },
            }),
        };
        const gemini: ModelFeatures = {
            case: "gemini",
            value: create(GeminiFeaturesSchema, { seed: {} }),
        };

        expect(
            statesOf(claude, {
                webSearch: { kind: "number", on: true, value: 9 },
                cacheControl: {
                    kind: "cache",
                    on: true,
                    mode: undefined,
                    ttl: AnthropicCacheTtl.ANTHROPIC_CACHE_TTL_5M,
                },
            }),
        ).toMatchObject({
            webSearch: { value: 5 },
            cacheControl: { ttl: AnthropicCacheTtl.ANTHROPIC_CACHE_TTL_5M },
        });
        expect(statesOf(unlimited)).toMatchObject({
            webSearch: { on: false, value: 1 },
            cacheControl: { on: false, ttl: undefined },
        });
        expect(
            statesOf(unlimited, {
                webSearch: { kind: "number", on: true, value: 40 },
                cacheControl: {
                    kind: "cache",
                    on: true,
                    mode: undefined,
                    ttl: AnthropicCacheTtl.ANTHROPIC_CACHE_TTL_1H,
                },
            }),
        ).toMatchObject({
            webSearch: { value: 40 },
            cacheControl: { ttl: AnthropicCacheTtl.ANTHROPIC_CACHE_TTL_1H },
        });
        expect(statesOf(gemini)).toEqual({
            seed: { kind: "number", on: false, value: 0 },
        });
        expect(
            statesOf(gemini, { seed: { kind: "number", on: true, value: -3 } }),
        ).toEqual({ seed: { kind: "number", on: true, value: -3 } });
    });
});

describe("buildRequestOptions", () => {
    it("sends switched-on parameters and omits switched-off fields", () => {
        const params = requestParams(chat, {
            temperature: { kind: "number", on: true, value: 0.4 },
            stop: { kind: "list", on: true, value: ["END"] },
        });

        const options = buildRequestOptions(chat, params, WebSearchMode.TOOL);

        expect(options).toEqual(
            create(RequestOptionsSchema, {
                format: {
                    case: "openaiChat",
                    value: {
                        reasoningEffort: OpenaiReasoningEffort.MEDIUM,
                        promptCacheOptions: {
                            mode: OpenaiPromptCacheMode.EXPLICIT,
                        },
                        temperature: 0.4,
                        stop: ["END"],
                        stream: true,
                    },
                },
            }),
        );
    });

    it("adds built-in web search options only in built-in web search mode", () => {
        const sized = buildRequestOptions(
            chat,
            requestParams(chat, {}),
            WebSearchMode.BUILTIN,
        );
        const unsized = buildRequestOptions(
            chat,
            requestParams(chat, {
                webSearchOptions: { kind: "number", on: false, value: 2 },
            }),
            WebSearchMode.BUILTIN,
        );
        const capped = buildRequestOptions(
            claude,
            requestParams(claude, {}),
            WebSearchMode.BUILTIN,
        );
        const local = buildRequestOptions(
            claude,
            requestParams(claude, {}),
            WebSearchMode.TOOL,
        );

        expect(sized.format.value).toHaveProperty(
            "webSearchOptions",
            create(OpenaiWebSearchOptionsSchema, {
                searchContextSize: OpenaiSearchContextSize.MEDIUM,
            }),
        );
        expect(unsized.format.value).toHaveProperty(
            "webSearchOptions",
            create(OpenaiWebSearchOptionsSchema),
        );
        expect(capped.format).toEqual({
            case: "anthropic",
            value: create(AnthropicOptionsSchema, {
                webSearch: { maxUses: 3 },
                cacheControl: { ttl: AnthropicCacheTtl.ANTHROPIC_CACHE_TTL_1H },
            }),
        });
        expect(local.format.value).not.toHaveProperty("webSearch");
    });

    it("wraps options in the model's API format", () => {
        const responses: ModelFeatures = {
            case: "openaiResponses",
            value: create(OpenaiResponsesFeaturesSchema, {
                store: { defaultValue: false },
            }),
        };
        const gemini: ModelFeatures = {
            case: "gemini",
            value: create(GeminiFeaturesSchema, { seed: { defaultValue: 7 } }),
        };

        expect(
            buildRequestOptions(
                responses,
                requestParams(responses, {}),
                WebSearchMode.OFF,
            ).format,
        ).toMatchObject({ case: "openaiResponses", value: { store: false } });
        expect(
            buildRequestOptions(
                gemini,
                requestParams(gemini, {}),
                WebSearchMode.OFF,
            ).format,
        ).toMatchObject({ case: "gemini", value: { seed: 7 } });
    });
});
