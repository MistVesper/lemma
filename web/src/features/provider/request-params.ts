import { create, fromJson } from "@bufbuild/protobuf";
import type { JsonValue } from "@bufbuild/protobuf";

import { RequestOptionsSchema, WebSearchMode } from "@/gen/lemma/v1/agent_pb";
import type { RequestOptions } from "@/gen/lemma/v1/agent_pb";
import { AnthropicOptionsSchema } from "@/gen/lemma/v1/anthropic_pb";
import { GeminiOptionsSchema } from "@/gen/lemma/v1/gemini_pb";
import { OpenaiChatOptionsSchema } from "@/gen/lemma/v1/openai_chat_pb";
import { OpenaiResponsesOptionsSchema } from "@/gen/lemma/v1/openai_responses_pb";

import { allowedValues, keepAllowed } from "./feature-catalog/allowed-values";
import type { FeatureConfig } from "./feature-catalog/feature-config";
import type { FeatureSpec } from "./feature-catalog/feature-spec";
import { jsonObject } from "./feature-catalog/json-fields";
import { featureEntries } from "./model-features";
import type { FeatureName } from "./model-features";
import type { ModelFeatures } from "./store";

/** A session's switch and value for one per-turn request parameter. */
export type ParamState =
    | { kind: "bool"; on: boolean; value: boolean }
    | { kind: "number"; on: boolean; value: number | undefined }
    | { kind: "list"; on: boolean; value: string[] }
    | {
          kind: "cache";
          on: boolean;
          mode: number | undefined;
          ttl: number | undefined;
      };

type ConfigOf<Kind extends FeatureConfig["kind"]> = Extract<
    FeatureConfig,
    { kind: Kind }
>;

type StateOf<Kind extends ParamState["kind"]> = Extract<
    ParamState,
    { kind: Kind }
>;

type NumberConfig = ConfigOf<"limit" | "range" | "seed" | "maxUses">;

type ParamControl =
    | { kind: "bool"; config: ConfigOf<"bool">; state: StateOf<"bool"> }
    | {
          kind: "choice";
          config: ConfigOf<"enum" | "thinkingTypes" | "searchContext">;
          state: StateOf<"number">;
      }
    | {
          kind: "number";
          config: NumberConfig;
          state: StateOf<"number"> & { value: number };
      }
    | { kind: "list"; config: ConfigOf<"stop">; state: StateOf<"list"> }
    | {
          kind: "cache";
          config: ConfigOf<"cacheTtl" | "promptCache">;
          state: StateOf<"cache">;
      };

/**
 * A mounted feature a session switches per turn; `kind` names the control that
 * sets it and pairs the feature's declaration with its current state.
 */
export type RequestParam = {
    name: FeatureName;
    spec: FeatureSpec;
} & ParamControl;

/**
 * The mounted per-turn parameters of a model, each holding its `stored` session
 * state fitted to the model, or the model defaults when unstored.
 */
export function requestParams(
    features: ModelFeatures,
    stored: Record<string, ParamState>,
): RequestParam[] {
    return featureEntries(features).flatMap(({ name, spec, config }) =>
        config === undefined || config.kind === "flag"
            ? []
            : [{ name, spec, ...paramControl(config, stored[name]) }],
    );
}

/**
 * The request options of one turn: switched-on parameters carry their values,
 * switched-off ones omit their wire fields, and built-in web search options
 * apply only in built-in web search mode.
 */
export function buildRequestOptions(
    features: ModelFeatures,
    params: RequestParam[],
    webSearchMode: WebSearchMode,
): RequestOptions {
    const builtin = webSearchMode === WebSearchMode.BUILTIN;
    const json = jsonObject(
        Object.fromEntries(
            params.map((param) => [param.name, optionJson(param, builtin)]),
        ),
    );
    switch (features.case) {
        case "openaiChat":
            return create(RequestOptionsSchema, {
                format: {
                    case: "openaiChat",
                    value: fromJson(OpenaiChatOptionsSchema, json),
                },
            });
        case "openaiResponses":
            return create(RequestOptionsSchema, {
                format: {
                    case: "openaiResponses",
                    value: fromJson(OpenaiResponsesOptionsSchema, json),
                },
            });
        case "anthropic":
            return create(RequestOptionsSchema, {
                format: {
                    case: "anthropic",
                    value: fromJson(AnthropicOptionsSchema, json),
                },
            });
        case "gemini":
            return create(RequestOptionsSchema, {
                format: {
                    case: "gemini",
                    value: fromJson(GeminiOptionsSchema, json),
                },
            });
    }
}

function paramControl(
    config: Exclude<FeatureConfig, { kind: "flag" }>,
    stored: ParamState | undefined,
): ParamControl {
    switch (config.kind) {
        case "bool":
            return {
                kind: "bool",
                config,
                state: {
                    kind: "bool",
                    on: stored?.on ?? config.defaultValue !== undefined,
                    value:
                        stored?.kind === "bool"
                            ? stored.value
                            : (config.defaultValue ?? true),
                },
            };
        case "stop": {
            const maxSequences =
                config.maxSequences > 0 ? config.maxSequences : config.cap;
            return {
                kind: "list",
                config: { ...config, maxSequences },
                state: {
                    kind: "list",
                    on: stored?.on ?? false,
                    value:
                        stored?.kind === "list"
                            ? stored.value.slice(0, maxSequences)
                            : [],
                },
            };
        }
        case "cacheTtl":
        case "promptCache": {
            const cached = stored?.kind === "cache" ? stored : undefined;
            const defaults = config.defaultValue;
            return {
                kind: "cache",
                config,
                state: {
                    kind: "cache",
                    on: stored?.on ?? defaults !== undefined,
                    mode: cached === undefined ? defaults?.mode : cached.mode,
                    ttl: keepAllowed(
                        cached === undefined ? defaults?.ttl : cached.ttl,
                        allowedValues(config),
                    ),
                },
            };
        }
        case "enum":
        case "thinkingTypes":
        case "searchContext": {
            const allowed = allowedValues(config);
            const value = stored?.kind === "number" ? stored.value : undefined;
            return {
                kind: "choice",
                config,
                state: {
                    kind: "number",
                    on: stored?.on ?? config.defaultValue !== undefined,
                    value:
                        keepAllowed(value ?? config.defaultValue, allowed) ??
                        allowed[0],
                },
            };
        }
        default: {
            const value = stored?.kind === "number" ? stored.value : undefined;
            return {
                kind: "number",
                config,
                state: {
                    kind: "number",
                    on: stored?.on ?? config.defaultValue !== undefined,
                    value: fitNumber(config, value ?? config.defaultValue),
                },
            };
        }
    }
}

function fitNumber(config: NumberConfig, value: number | undefined): number {
    switch (config.kind) {
        case "limit": {
            const cap = config.max > 0 ? config.max : Infinity;
            return clamp(value ?? Math.min(config.initial, cap), 1, cap);
        }
        case "range": {
            const fitted = clamp(
                value ?? config.initial,
                config.min,
                config.max,
            );
            return config.integer ? Math.round(fitted) : fitted;
        }
        case "maxUses":
            return clamp(
                value ?? config.limit ?? 1,
                1,
                config.limit ?? Infinity,
            );
        case "seed":
            return value ?? 0;
    }
}

function clamp(value: number, min: number, max: number): number {
    return Math.min(Math.max(value, min), max);
}

function optionJson(
    { config, state }: RequestParam,
    builtin: boolean,
): JsonValue | undefined {
    const value = state.on ? stateJson(state) : undefined;
    switch (config.kind) {
        case "searchContext":
            return builtin
                ? jsonObject({ searchContextSize: value })
                : undefined;
        case "maxUses":
            return builtin ? jsonObject({ maxUses: value }) : undefined;
        default:
            return value;
    }
}

function stateJson(state: ParamState): JsonValue | undefined {
    switch (state.kind) {
        case "bool":
        case "number":
        case "list":
            return state.value;
        case "cache":
            return jsonObject({ mode: state.mode, ttl: state.ttl });
    }
}
