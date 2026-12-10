import {
    OpenaiPromptCacheMode,
    OpenaiPromptCacheRetention,
    OpenaiPromptCacheTtl,
    OpenaiReasoningEffort,
    OpenaiSearchContextSize,
    OpenaiServiceTier,
    OpenaiThinkingType,
    OpenaiToolChoice,
    OpenaiVerbosity,
} from "@/gen/lemma/v1/openai_chat_pb";
import {
    OpenaiReasoningContext,
    OpenaiReasoningMode,
    OpenaiReasoningSummary,
    OpenaiResponsesPromptCacheTtl,
    OpenaiResponsesServiceTier,
} from "@/gen/lemma/v1/openai_responses_pb";

import { enumChoices } from "./feature-spec";

export const OPENAI_REASONING_EFFORTS = enumChoices({
    [OpenaiReasoningEffort.NONE]: "none",
    [OpenaiReasoningEffort.MINIMAL]: "minimal",
    [OpenaiReasoningEffort.LOW]: "low",
    [OpenaiReasoningEffort.MEDIUM]: "medium",
    [OpenaiReasoningEffort.HIGH]: "high",
    [OpenaiReasoningEffort.XHIGH]: "xhigh",
    [OpenaiReasoningEffort.MAX]: "max",
} satisfies Record<
    Exclude<OpenaiReasoningEffort, OpenaiReasoningEffort.UNSPECIFIED>,
    string
>);

export const OPENAI_THINKING_TYPES = enumChoices({
    [OpenaiThinkingType.ENABLED]: "enabled",
    [OpenaiThinkingType.DISABLED]: "disabled",
} satisfies Record<
    Exclude<OpenaiThinkingType, OpenaiThinkingType.UNSPECIFIED>,
    string
>);

export const OPENAI_SERVICE_TIERS = enumChoices({
    [OpenaiServiceTier.AUTO]: "auto",
    [OpenaiServiceTier.DEFAULT]: "default",
    [OpenaiServiceTier.FLEX]: "flex",
    [OpenaiServiceTier.SCALE]: "scale",
    [OpenaiServiceTier.PRIORITY]: "priority",
    [OpenaiServiceTier.FAST]: "fast",
} satisfies Record<
    Exclude<OpenaiServiceTier, OpenaiServiceTier.UNSPECIFIED>,
    string
>);

export const OPENAI_SEARCH_CONTEXT_SIZES = enumChoices({
    [OpenaiSearchContextSize.LOW]: "low",
    [OpenaiSearchContextSize.MEDIUM]: "medium",
    [OpenaiSearchContextSize.HIGH]: "high",
} satisfies Record<
    Exclude<OpenaiSearchContextSize, OpenaiSearchContextSize.UNSPECIFIED>,
    string
>);

export const OPENAI_VERBOSITIES = enumChoices({
    [OpenaiVerbosity.LOW]: "low",
    [OpenaiVerbosity.MEDIUM]: "medium",
    [OpenaiVerbosity.HIGH]: "high",
} satisfies Record<
    Exclude<OpenaiVerbosity, OpenaiVerbosity.UNSPECIFIED>,
    string
>);

export const OPENAI_PROMPT_CACHE_MODES = enumChoices({
    [OpenaiPromptCacheMode.IMPLICIT]: "implicit",
    [OpenaiPromptCacheMode.EXPLICIT]: "explicit",
} satisfies Record<
    Exclude<OpenaiPromptCacheMode, OpenaiPromptCacheMode.UNSPECIFIED>,
    string
>);

export const OPENAI_PROMPT_CACHE_TTLS = enumChoices({
    [OpenaiPromptCacheTtl.OPENAI_PROMPT_CACHE_TTL_30M]: "30m",
} satisfies Record<
    Exclude<
        OpenaiPromptCacheTtl,
        OpenaiPromptCacheTtl.OPENAI_PROMPT_CACHE_TTL_UNSPECIFIED
    >,
    string
>);

export const OPENAI_PROMPT_CACHE_RETENTIONS = enumChoices({
    [OpenaiPromptCacheRetention.OPENAI_PROMPT_CACHE_RETENTION_IN_MEMORY]:
        "in_memory",
    [OpenaiPromptCacheRetention.OPENAI_PROMPT_CACHE_RETENTION_24H]: "24h",
} satisfies Record<
    Exclude<
        OpenaiPromptCacheRetention,
        OpenaiPromptCacheRetention.OPENAI_PROMPT_CACHE_RETENTION_UNSPECIFIED
    >,
    string
>);

export const OPENAI_TOOL_CHOICES = enumChoices({
    [OpenaiToolChoice.AUTO]: "auto",
    [OpenaiToolChoice.NONE]: "none",
    [OpenaiToolChoice.REQUIRED]: "required",
    [OpenaiToolChoice.REQUIRED_FIRST_STEP]: "required_first_step",
} satisfies Record<
    Exclude<OpenaiToolChoice, OpenaiToolChoice.UNSPECIFIED>,
    string
>);

export const OPENAI_REASONING_SUMMARIES = enumChoices({
    [OpenaiReasoningSummary.AUTO]: "auto",
    [OpenaiReasoningSummary.CONCISE]: "concise",
    [OpenaiReasoningSummary.DETAILED]: "detailed",
} satisfies Record<
    Exclude<OpenaiReasoningSummary, OpenaiReasoningSummary.UNSPECIFIED>,
    string
>);

export const OPENAI_REASONING_CONTEXTS = enumChoices({
    [OpenaiReasoningContext.AUTO]: "auto",
    [OpenaiReasoningContext.CURRENT_TURN]: "current_turn",
    [OpenaiReasoningContext.ALL_TURNS]: "all_turns",
} satisfies Record<
    Exclude<OpenaiReasoningContext, OpenaiReasoningContext.UNSPECIFIED>,
    string
>);

export const OPENAI_REASONING_MODES = enumChoices({
    [OpenaiReasoningMode.STANDARD]: "standard",
    [OpenaiReasoningMode.PRO]: "pro",
} satisfies Record<
    Exclude<OpenaiReasoningMode, OpenaiReasoningMode.UNSPECIFIED>,
    string
>);

export const OPENAI_RESPONSES_SERVICE_TIERS = enumChoices({
    [OpenaiResponsesServiceTier.AUTO]: "auto",
    [OpenaiResponsesServiceTier.DEFAULT]: "default",
    [OpenaiResponsesServiceTier.FLEX]: "flex",
    [OpenaiResponsesServiceTier.SCALE]: "scale",
    [OpenaiResponsesServiceTier.PRIORITY]: "priority",
    [OpenaiResponsesServiceTier.FAST]: "fast",
    [OpenaiResponsesServiceTier.ULTRAFAST]: "ultrafast",
} satisfies Record<
    Exclude<OpenaiResponsesServiceTier, OpenaiResponsesServiceTier.UNSPECIFIED>,
    string
>);

export const OPENAI_RESPONSES_PROMPT_CACHE_TTLS = enumChoices({
    [OpenaiResponsesPromptCacheTtl.OPENAI_RESPONSES_PROMPT_CACHE_TTL_30M]:
        "30m",
    [OpenaiResponsesPromptCacheTtl.OPENAI_RESPONSES_PROMPT_CACHE_TTL_12H]:
        "12h",
} satisfies Record<
    Exclude<
        OpenaiResponsesPromptCacheTtl,
        OpenaiResponsesPromptCacheTtl.OPENAI_RESPONSES_PROMPT_CACHE_TTL_UNSPECIFIED
    >,
    string
>);
