import { create } from "@bufbuild/protobuf";

import { AnthropicFeaturesSchema } from "@/gen/lemma/v1/anthropic_pb";
import { GeminiFeaturesSchema } from "@/gen/lemma/v1/gemini_pb";
import { OpenaiChatFeaturesSchema } from "@/gen/lemma/v1/openai_chat_pb";
import { OpenaiResponsesFeaturesSchema } from "@/gen/lemma/v1/openai_responses_pb";

import type { ApiFormat } from "./api-format";
import type { Model, ModelFeatures } from "./store";

/**
 * An enabled tool-calling model with the streaming defaults the daemon gives
 * models missing from a provider list.
 */
export function newModel(id: string, apiFormat: ApiFormat): Model {
    return {
        id,
        name: id,
        enabled: true,
        contextWindow: undefined,
        vendor: "",
        releaseDate: "",
        features: newModelFeatures(apiFormat),
    };
}

function newModelFeatures(apiFormat: ApiFormat): ModelFeatures {
    const stream = { defaultValue: true };
    switch (apiFormat) {
        case "openai":
            return {
                case: "openaiChat",
                value: create(OpenaiChatFeaturesSchema, {
                    tools: true,
                    streamIncludeUsage: true,
                    stream,
                }),
            };
        case "openai_responses":
            return {
                case: "openaiResponses",
                value: create(OpenaiResponsesFeaturesSchema, {
                    tools: true,
                    stream,
                    store: { defaultValue: false },
                }),
            };
        case "anthropic":
            return {
                case: "anthropic",
                value: create(AnthropicFeaturesSchema, {
                    tools: true,
                    stream,
                    maxTokens: { max: 32768, defaultValue: 32768 },
                }),
            };
        case "gemini":
            return {
                case: "gemini",
                value: create(GeminiFeaturesSchema, {
                    tools: true,
                    stream,
                    store: { defaultValue: false },
                }),
            };
    }
}
