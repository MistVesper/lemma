import {
    AnthropicCacheTtl,
    AnthropicEffort,
    AnthropicServiceTier,
    AnthropicSpeed,
    AnthropicThinkingDisplay,
    AnthropicThinkingType,
    AnthropicToolChoice,
} from "@/gen/lemma/v1/anthropic_pb";
import {
    GeminiFunctionCallingMode,
    GeminiMediaResolution,
    GeminiServiceTier,
    GeminiThinkingLevel,
} from "@/gen/lemma/v1/gemini_pb";

import { enumChoices } from "./feature-spec";

export const ANTHROPIC_EFFORTS = enumChoices({
    [AnthropicEffort.LOW]: "low",
    [AnthropicEffort.MEDIUM]: "medium",
    [AnthropicEffort.HIGH]: "high",
    [AnthropicEffort.XHIGH]: "xhigh",
    [AnthropicEffort.MAX]: "max",
} satisfies Record<
    Exclude<AnthropicEffort, AnthropicEffort.UNSPECIFIED>,
    string
>);

export const ANTHROPIC_THINKING_TYPES = enumChoices({
    [AnthropicThinkingType.ADAPTIVE]: "adaptive",
    [AnthropicThinkingType.ENABLED]: "enabled",
    [AnthropicThinkingType.DISABLED]: "disabled",
    [AnthropicThinkingType.BETWEEN_TOOLS]: "between_tools",
} satisfies Record<
    Exclude<AnthropicThinkingType, AnthropicThinkingType.UNSPECIFIED>,
    string
>);

export const ANTHROPIC_THINKING_DISPLAYS = enumChoices({
    [AnthropicThinkingDisplay.SUMMARIZED]: "summarized",
    [AnthropicThinkingDisplay.OMITTED]: "omitted",
} satisfies Record<
    Exclude<AnthropicThinkingDisplay, AnthropicThinkingDisplay.UNSPECIFIED>,
    string
>);

export const ANTHROPIC_CACHE_TTLS = enumChoices({
    [AnthropicCacheTtl.ANTHROPIC_CACHE_TTL_5M]: "5m",
    [AnthropicCacheTtl.ANTHROPIC_CACHE_TTL_1H]: "1h",
} satisfies Record<
    Exclude<
        AnthropicCacheTtl,
        AnthropicCacheTtl.ANTHROPIC_CACHE_TTL_UNSPECIFIED
    >,
    string
>);

export const ANTHROPIC_SERVICE_TIERS = enumChoices({
    [AnthropicServiceTier.AUTO]: "auto",
    [AnthropicServiceTier.STANDARD_ONLY]: "standard_only",
} satisfies Record<
    Exclude<AnthropicServiceTier, AnthropicServiceTier.UNSPECIFIED>,
    string
>);

export const ANTHROPIC_SPEEDS = enumChoices({
    [AnthropicSpeed.STANDARD]: "standard",
    [AnthropicSpeed.FAST]: "fast",
} satisfies Record<
    Exclude<AnthropicSpeed, AnthropicSpeed.UNSPECIFIED>,
    string
>);

export const ANTHROPIC_TOOL_CHOICES = enumChoices({
    [AnthropicToolChoice.AUTO]: "auto",
    [AnthropicToolChoice.NONE]: "none",
    [AnthropicToolChoice.ANY]: "any",
    [AnthropicToolChoice.ANY_FIRST_STEP]: "any_first_step",
} satisfies Record<
    Exclude<AnthropicToolChoice, AnthropicToolChoice.UNSPECIFIED>,
    string
>);

export const GEMINI_THINKING_LEVELS = enumChoices({
    [GeminiThinkingLevel.MINIMAL]: "MINIMAL",
    [GeminiThinkingLevel.LOW]: "LOW",
    [GeminiThinkingLevel.MEDIUM]: "MEDIUM",
    [GeminiThinkingLevel.HIGH]: "HIGH",
    [GeminiThinkingLevel.XHIGH]: "XHIGH",
} satisfies Record<
    Exclude<GeminiThinkingLevel, GeminiThinkingLevel.UNSPECIFIED>,
    string
>);

export const GEMINI_SERVICE_TIERS = enumChoices({
    [GeminiServiceTier.STANDARD]: "standard",
    [GeminiServiceTier.FLEX]: "flex",
    [GeminiServiceTier.PRIORITY]: "priority",
} satisfies Record<
    Exclude<GeminiServiceTier, GeminiServiceTier.UNSPECIFIED>,
    string
>);

export const GEMINI_FUNCTION_CALLING_MODES = enumChoices({
    [GeminiFunctionCallingMode.AUTO]: "AUTO",
    [GeminiFunctionCallingMode.NONE]: "NONE",
    [GeminiFunctionCallingMode.ANY]: "ANY",
    [GeminiFunctionCallingMode.VALIDATED]: "VALIDATED",
    [GeminiFunctionCallingMode.ANY_FIRST_STEP]: "ANY_FIRST_STEP",
} satisfies Record<
    Exclude<GeminiFunctionCallingMode, GeminiFunctionCallingMode.UNSPECIFIED>,
    string
>);

export const GEMINI_MEDIA_RESOLUTIONS = enumChoices({
    [GeminiMediaResolution.LOW]: "MEDIA_RESOLUTION_LOW",
    [GeminiMediaResolution.MEDIUM]: "MEDIA_RESOLUTION_MEDIUM",
    [GeminiMediaResolution.HIGH]: "MEDIA_RESOLUTION_HIGH",
} satisfies Record<
    Exclude<GeminiMediaResolution, GeminiMediaResolution.UNSPECIFIED>,
    string
>);
