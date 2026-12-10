import type { FeatureSpec } from "./feature-spec";
import {
    OPENAI_PROMPT_CACHE_RETENTIONS,
    OPENAI_TOOL_CHOICES,
} from "./openai-enum-choices";

/**
 * Features OpenAI Chat Completions and Responses send under the same wire
 * field.
 */
export const OPENAI_SHARED_SPECS = {
    stream: { kind: "bool", surface: "params", wire: "stream" },
    toolChoice: {
        kind: "enum",
        surface: "params",
        wire: "tool_choice",
        choices: OPENAI_TOOL_CHOICES,
    },
    promptCacheRetention: {
        kind: "enum",
        surface: "params",
        wire: "prompt_cache_retention",
        vendors: ["legacy"],
        choices: OPENAI_PROMPT_CACHE_RETENTIONS,
    },
    temperature: {
        kind: "range",
        surface: "params",
        wire: "temperature",
        integer: false,
        min: 0,
        max: 2,
        step: 0.1,
        initial: 1,
    },
    topP: {
        kind: "range",
        surface: "params",
        wire: "top_p",
        integer: false,
        min: 0,
        max: 1,
        step: 0.05,
        initial: 1,
    },
    parallelToolCalls: {
        kind: "bool",
        surface: "params",
        wire: "parallel_tool_calls",
    },
} satisfies Record<string, FeatureSpec>;
