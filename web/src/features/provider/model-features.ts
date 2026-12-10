import { clone, mergeFromJson, toJson } from "@bufbuild/protobuf";
import type { DescMessage, MessageShape } from "@bufbuild/protobuf";

import { AnthropicFeaturesSchema } from "@/gen/lemma/v1/anthropic_pb";
import { GeminiFeaturesSchema } from "@/gen/lemma/v1/gemini_pb";
import { OpenaiChatFeaturesSchema } from "@/gen/lemma/v1/openai_chat_pb";
import { OpenaiResponsesFeaturesSchema } from "@/gen/lemma/v1/openai_responses_pb";

import { ANTHROPIC_SPECS } from "./feature-catalog/anthropic";
import {
    featureConfigJson,
    readFeatureConfig,
} from "./feature-catalog/feature-config";
import type { FeatureConfig } from "./feature-catalog/feature-config";
import type { FeatureSpec } from "./feature-catalog/feature-spec";
import { GEMINI_SPECS } from "./feature-catalog/gemini";
import { OPENAI_CHAT_SPECS } from "./feature-catalog/openai-chat";
import { OPENAI_RESPONSES_SPECS } from "./feature-catalog/openai-responses";
import type { ModelFeatures } from "./store";

/** A field name of any API format's features message. */
export type FeatureName =
    | keyof typeof OPENAI_CHAT_SPECS
    | keyof typeof OPENAI_RESPONSES_SPECS
    | keyof typeof ANTHROPIC_SPECS
    | keyof typeof GEMINI_SPECS;

/** A feature of a model's API format with its declaration when mounted. */
export interface FeatureEntry {
    name: FeatureName;
    spec: FeatureSpec;
    config: FeatureConfig | undefined;
}

const FORMATS: Record<
    ModelFeatures["case"],
    { schema: DescMessage; specs: Partial<Record<FeatureName, FeatureSpec>> }
> = {
    openaiChat: { schema: OpenaiChatFeaturesSchema, specs: OPENAI_CHAT_SPECS },
    openaiResponses: {
        schema: OpenaiResponsesFeaturesSchema,
        specs: OPENAI_RESPONSES_SPECS,
    },
    anthropic: { schema: AnthropicFeaturesSchema, specs: ANTHROPIC_SPECS },
    gemini: { schema: GeminiFeaturesSchema, specs: GEMINI_SPECS },
};

const FEATURE_NAMES: ReadonlySet<string> = new Set(
    Object.values(FORMATS).flatMap(({ specs }) => Object.keys(specs)),
);

/** Every feature of the model's API format, in proto field order. */
export function featureEntries(features: ModelFeatures): FeatureEntry[] {
    const { schema, specs } = FORMATS[features.case];
    const root = toJson(schema, features.value, { enumAsInteger: true });
    return Object.entries(specs)
        .filter(isNamedSpec)
        .map(([name, spec]) => ({
            name,
            spec,
            config: readFeatureConfig(spec, root, name),
        }));
}

function isNamedSpec(
    entry: [string, FeatureSpec | undefined],
): entry is [FeatureName, FeatureSpec] {
    return FEATURE_NAMES.has(entry[0]);
}

/**
 * `features` with feature `name` declared as `config`, or unmounted when
 * `config` is undefined.
 */
export function withFeatureConfig(
    features: ModelFeatures,
    name: string,
    config: FeatureConfig | undefined,
): ModelFeatures {
    switch (features.case) {
        case "openaiChat":
            return {
                case: "openaiChat",
                value: rewrite(
                    OpenaiChatFeaturesSchema,
                    features.value,
                    name,
                    config,
                ),
            };
        case "openaiResponses":
            return {
                case: "openaiResponses",
                value: rewrite(
                    OpenaiResponsesFeaturesSchema,
                    features.value,
                    name,
                    config,
                ),
            };
        case "anthropic":
            return {
                case: "anthropic",
                value: rewrite(
                    AnthropicFeaturesSchema,
                    features.value,
                    name,
                    config,
                ),
            };
        case "gemini":
            return {
                case: "gemini",
                value: rewrite(
                    GeminiFeaturesSchema,
                    features.value,
                    name,
                    config,
                ),
            };
    }
}

function rewrite<Desc extends DescMessage>(
    schema: Desc,
    message: MessageShape<Desc>,
    name: string,
    config: FeatureConfig | undefined,
): MessageShape<Desc> {
    const cleared = mergeFromJson(schema, clone(schema, message), {
        [name]: null,
    });
    return config === undefined
        ? cleared
        : mergeFromJson(schema, cleared, { [name]: featureConfigJson(config) });
}
