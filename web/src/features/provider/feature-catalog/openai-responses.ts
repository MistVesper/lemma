import type { OpenaiResponsesFeatures } from "@/gen/lemma/v1/openai_responses_pb";

import type { FeatureSpecs } from "./feature-spec";
import {
    OPENAI_PROMPT_CACHE_MODES,
    OPENAI_REASONING_CONTEXTS,
    OPENAI_REASONING_EFFORTS,
    OPENAI_REASONING_MODES,
    OPENAI_REASONING_SUMMARIES,
    OPENAI_RESPONSES_PROMPT_CACHE_TTLS,
    OPENAI_RESPONSES_SERVICE_TIERS,
    OPENAI_SEARCH_CONTEXT_SIZES,
    OPENAI_VERBOSITIES,
} from "./openai-enum-choices";
import { OPENAI_SHARED_SPECS } from "./openai-shared-specs";

/** OpenAI Responses features in proto field order. */
export const OPENAI_RESPONSES_SPECS: FeatureSpecs<OpenaiResponsesFeatures> = {
    tools: {
        kind: "flag",
        surface: "capability",
        wire: 'tools[].type: "function"',
    },
    encryptedReasoning: {
        kind: "flag",
        surface: "capability",
        wire: 'include[]: "reasoning.encrypted_content"',
    },
    promptCacheKey: {
        kind: "flag",
        surface: "capability",
        wire: "prompt_cache_key",
    },
    imageInput: {
        kind: "flag",
        surface: "capability",
        wire: "input[].content[].input_image",
    },
    fileInput: {
        kind: "flag",
        surface: "capability",
        wire: "input[].content[].input_file",
    },
    stream: OPENAI_SHARED_SPECS.stream,
    store: { kind: "bool", surface: "params", wire: "store" },
    reasoningEffort: {
        kind: "enum",
        surface: "pill",
        wire: "reasoning.effort",
        choices: OPENAI_REASONING_EFFORTS,
    },
    reasoningSummary: {
        kind: "enum",
        surface: "params",
        wire: "reasoning.summary",
        choices: OPENAI_REASONING_SUMMARIES,
    },
    reasoningContext: {
        kind: "enum",
        surface: "params",
        wire: "reasoning.context",
        choices: OPENAI_REASONING_CONTEXTS,
    },
    reasoningMode: {
        kind: "enum",
        surface: "params",
        wire: "reasoning.mode",
        choices: OPENAI_REASONING_MODES,
    },
    serviceTier: {
        kind: "enum",
        surface: "pill",
        wire: "service_tier",
        choices: OPENAI_RESPONSES_SERVICE_TIERS,
    },
    webSearch: {
        kind: "searchContext",
        surface: "web",
        wire: 'tools[].type: "web_search"',
        choices: OPENAI_SEARCH_CONTEXT_SIZES,
    },
    toolChoice: OPENAI_SHARED_SPECS.toolChoice,
    maxOutputTokens: {
        kind: "limit",
        surface: "params",
        wire: "max_output_tokens",
        mountMax: 32768,
    },
    maxToolCalls: {
        kind: "limit",
        surface: "params",
        wire: "max_tool_calls",
        mountMax: 32,
    },
    textVerbosity: {
        kind: "enum",
        surface: "params",
        wire: "text.verbosity",
        choices: OPENAI_VERBOSITIES,
    },
    promptCacheOptions: {
        kind: "promptCache",
        surface: "params",
        wire: "prompt_cache_options",
        modes: OPENAI_PROMPT_CACHE_MODES,
        choices: OPENAI_RESPONSES_PROMPT_CACHE_TTLS,
    },
    promptCacheRetention: OPENAI_SHARED_SPECS.promptCacheRetention,
    temperature: OPENAI_SHARED_SPECS.temperature,
    topP: OPENAI_SHARED_SPECS.topP,
    parallelToolCalls: OPENAI_SHARED_SPECS.parallelToolCalls,
};
