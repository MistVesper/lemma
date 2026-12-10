import { create } from "@bufbuild/protobuf";
import type { DescField, DescMessage } from "@bufbuild/protobuf";
import { describe, expect, it } from "vitest";

import {
    AnthropicCacheTtl,
    AnthropicEffort,
    AnthropicFeaturesSchema,
    AnthropicThinkingType,
} from "@/gen/lemma/v1/anthropic_pb";
import { GeminiFeaturesSchema } from "@/gen/lemma/v1/gemini_pb";
import {
    OpenaiChatFeaturesSchema,
    OpenaiPromptCacheMode,
    OpenaiPromptCacheTtl,
    OpenaiReasoningEffort,
} from "@/gen/lemma/v1/openai_chat_pb";
import { OpenaiResponsesFeaturesSchema } from "@/gen/lemma/v1/openai_responses_pb";

import { mountConfig } from "./feature-catalog/feature-config";
import type { FeatureConfig } from "./feature-catalog/feature-config";
import {
    OPENAI_PROMPT_CACHE_MODES,
    OPENAI_PROMPT_CACHE_TTLS,
    OPENAI_REASONING_EFFORTS,
    OPENAI_SEARCH_CONTEXT_SIZES,
    OPENAI_THINKING_TYPES,
} from "./feature-catalog/openai-enum-choices";
import { featureEntries, withFeatureConfig } from "./model-features";
import type { ModelFeatures } from "./store";

const FORMATS: [string, ModelFeatures, DescMessage][] = [
    [
        "openaiChat",
        { case: "openaiChat", value: create(OpenaiChatFeaturesSchema) },
        OpenaiChatFeaturesSchema,
    ],
    [
        "openaiResponses",
        {
            case: "openaiResponses",
            value: create(OpenaiResponsesFeaturesSchema),
        },
        OpenaiResponsesFeaturesSchema,
    ],
    [
        "anthropic",
        { case: "anthropic", value: create(AnthropicFeaturesSchema) },
        AnthropicFeaturesSchema,
    ],
    [
        "gemini",
        { case: "gemini", value: create(GeminiFeaturesSchema) },
        GeminiFeaturesSchema,
    ],
];

const KIND_BY_MESSAGE: Record<string, string> = {
    BoolFeature: "bool",
    TokenLimitFeature: "limit",
    IntRangeFeature: "range",
    FloatRangeFeature: "range",
    ThinkingBudgetFeature: "range",
    StopFeature: "stop",
    StopSequencesFeature: "stop",
    SeedFeature: "seed",
    ThinkingFeature: "thinkingTypes",
    WebSearchOptionsFeature: "searchContext",
    WebSearchFeature: "maxUses",
    CacheControlFeature: "cacheTtl",
    PromptCacheOptionsFeature: "promptCache",
};

function protoKind(field: DescField): string {
    if (field.fieldKind !== "message") {
        return "flag";
    }
    const shape = field.message.name.replace(
        /^(OpenaiResponses|Openai|Anthropic|Gemini)/u,
        "",
    );
    return KIND_BY_MESSAGE[shape] ?? "enum";
}

const configsOf = (features: ModelFeatures) =>
    Object.fromEntries(
        featureEntries(features).map(({ name, config }) => [name, config]),
    );

const claude: ModelFeatures = {
    case: "anthropic",
    value: create(AnthropicFeaturesSchema, {
        tools: true,
        stream: { defaultValue: true },
        maxTokens: { max: 128000, defaultValue: 128000 },
        effort: {
            values: [AnthropicEffort.MEDIUM, AnthropicEffort.HIGH],
            defaultValue: AnthropicEffort.HIGH,
        },
        thinking: {
            types: [AnthropicThinkingType.ADAPTIVE],
            defaultType: AnthropicThinkingType.ADAPTIVE,
        },
        webSearch: {},
        cacheControl: {
            ttls: [
                AnthropicCacheTtl.ANTHROPIC_CACHE_TTL_5M,
                AnthropicCacheTtl.ANTHROPIC_CACHE_TTL_1H,
            ],
            defaultValue: {},
        },
        stopSequences: { maxSequences: 16 },
        temperature: { min: 0, max: 1 },
    }),
};

describe("featureEntries", () => {
    it.each(FORMATS)(
        "lists every %s field in proto order with its proto shape",
        (_format, features, schema) => {
            expect(
                featureEntries(features).map(({ name, spec }) => [
                    name,
                    spec.kind,
                ]),
            ).toEqual(
                schema.fields.map((field) => [
                    field.localName,
                    protoKind(field),
                ]),
            );
        },
    );

    it("reads the mounted declarations of a model and leaves the rest unmounted", () => {
        expect(configsOf(claude)).toMatchObject({
            tools: { kind: "flag" },
            imageInput: undefined,
            deepseekWebSearch: undefined,
            stream: { kind: "bool", defaultValue: true },
            maxTokens: { kind: "limit", max: 128000, defaultValue: 128000 },
            effort: {
                kind: "enum",
                allowed: [AnthropicEffort.MEDIUM, AnthropicEffort.HIGH],
                defaultValue: AnthropicEffort.HIGH,
            },
            thinking: {
                kind: "thinkingTypes",
                allowed: [AnthropicThinkingType.ADAPTIVE],
                defaultValue: AnthropicThinkingType.ADAPTIVE,
            },
            thinkingBudgetTokens: undefined,
            webSearch: {
                kind: "maxUses",
                limit: undefined,
                defaultValue: undefined,
            },
            cacheControl: {
                kind: "cacheTtl",
                modes: [],
                allowed: [
                    AnthropicCacheTtl.ANTHROPIC_CACHE_TTL_5M,
                    AnthropicCacheTtl.ANTHROPIC_CACHE_TTL_1H,
                ],
                defaultValue: { mode: undefined, ttl: undefined },
            },
            stopSequences: { kind: "stop", maxSequences: 16 },
            temperature: {
                kind: "range",
                min: 0,
                max: 1,
                defaultValue: undefined,
                integer: false,
            },
        });
    });
});

describe("withFeatureConfig", () => {
    it.each(FORMATS)(
        "mounts and unmounts every %s feature on its own",
        (_format, features) => {
            for (const { name, spec } of featureEntries(features)) {
                const mounted = withFeatureConfig(
                    features,
                    name,
                    mountConfig(spec),
                );
                const declared = featureEntries(mounted).filter(
                    ({ config }) => config !== undefined,
                );

                expect(declared).toEqual([
                    { name, spec, config: mountConfig(spec) },
                ]);
                expect(
                    configsOf(withFeatureConfig(mounted, name, undefined)),
                ).toEqual(configsOf(features));
            }
        },
    );

    it("rewrites one declaration and keeps the other features", () => {
        const effort: FeatureConfig = {
            kind: "enum",
            choices: [],
            allowed: [AnthropicEffort.HIGH],
            defaultValue: undefined,
        };
        const cache: FeatureConfig = {
            kind: "cacheTtl",
            modes: [],
            choices: [],
            allowed: [AnthropicCacheTtl.ANTHROPIC_CACHE_TTL_1H],
            defaultValue: {
                mode: undefined,
                ttl: AnthropicCacheTtl.ANTHROPIC_CACHE_TTL_1H,
            },
        };

        const edited = withFeatureConfig(
            withFeatureConfig(claude, "effort", effort),
            "cacheControl",
            cache,
        );

        expect(configsOf(edited)).toMatchObject({
            effort: {
                allowed: [AnthropicEffort.HIGH],
                defaultValue: undefined,
            },
            cacheControl: {
                allowed: [AnthropicCacheTtl.ANTHROPIC_CACHE_TTL_1H],
                defaultValue: {
                    mode: undefined,
                    ttl: AnthropicCacheTtl.ANTHROPIC_CACHE_TTL_1H,
                },
            },
            maxTokens: { max: 128000, defaultValue: 128000 },
        });
        expect(configsOf(claude)).toMatchObject({
            effort: { defaultValue: AnthropicEffort.HIGH },
        });
    });

    it("writes every kind of default value", () => {
        const chat: ModelFeatures = {
            case: "openaiChat",
            value: create(OpenaiChatFeaturesSchema),
        };
        const defaults: Record<string, FeatureConfig> = {
            reasoningEffort: {
                kind: "enum",
                choices: OPENAI_REASONING_EFFORTS,
                allowed: [
                    OpenaiReasoningEffort.LOW,
                    OpenaiReasoningEffort.HIGH,
                ],
                defaultValue: OpenaiReasoningEffort.HIGH,
            },
            thinking: {
                kind: "thinkingTypes",
                choices: OPENAI_THINKING_TYPES,
                allowed: [],
                defaultValue: 2,
            },
            webSearchOptions: {
                kind: "searchContext",
                choices: OPENAI_SEARCH_CONTEXT_SIZES,
                allowed: [1],
                defaultValue: 1,
            },
            store: { kind: "bool", defaultValue: false },
            maxTokens: {
                kind: "limit",
                initial: 32768,
                max: 0,
                defaultValue: 4096,
            },
            topK: {
                kind: "range",
                integer: true,
                step: 1,
                initial: 40,
                floor: 1,
                ceiling: 100,
                min: 1,
                max: 50,
                defaultValue: 20,
            },
            stop: { kind: "stop", cap: 4, maxSequences: 2 },
            promptCacheOptions: {
                kind: "promptCache",
                modes: OPENAI_PROMPT_CACHE_MODES,
                choices: OPENAI_PROMPT_CACHE_TTLS,
                allowed: [OpenaiPromptCacheTtl.OPENAI_PROMPT_CACHE_TTL_30M],
                defaultValue: {
                    mode: OpenaiPromptCacheMode.EXPLICIT,
                    ttl: OpenaiPromptCacheTtl.OPENAI_PROMPT_CACHE_TTL_30M,
                },
            },
        };

        const written = Object.entries(defaults).reduce<ModelFeatures>(
            (features, [name, config]) =>
                withFeatureConfig(features, name, config),
            chat,
        );

        expect(configsOf(written)).toMatchObject(defaults);
    });

    it("writes Gemini seeds and Anthropic web search limits", () => {
        const seeded = withFeatureConfig(
            { case: "gemini", value: create(GeminiFeaturesSchema) },
            "seed",
            { kind: "seed", defaultValue: -7 },
        );
        const limited = withFeatureConfig(claude, "webSearch", {
            kind: "maxUses",
            limit: 5,
            defaultValue: 3,
        });

        expect(configsOf(seeded)).toMatchObject({
            seed: { kind: "seed", defaultValue: -7 },
        });
        expect(configsOf(limited)).toMatchObject({
            webSearch: { kind: "maxUses", limit: 5, defaultValue: 3 },
        });
    });
});
