//! Model interface between the agent loop and model adapters: the request
//! one step sends, the stream it receives, and the contracts that bind a
//! provider endpoint to an adapter. It performs no IO.

mod adapter;
mod anthropic;
mod endpoint;
mod gemini;
mod model_error;
mod model_request;
mod openai_chat;
mod openai_responses;
mod request_options;

pub use adapter::{Adapter, BoxEventStream, Connector};
pub use anthropic::{
    AnthropicBoolFeature, AnthropicCacheControl, AnthropicCacheControlFeature, AnthropicCacheTtl,
    AnthropicEffort, AnthropicEffortFeature, AnthropicFeatures, AnthropicFloatRangeFeature,
    AnthropicIntRangeFeature, AnthropicOptions, AnthropicRequest, AnthropicServiceTier,
    AnthropicServiceTierFeature, AnthropicSpeed, AnthropicSpeedFeature,
    AnthropicStopSequencesFeature, AnthropicThinkingDisplay, AnthropicThinkingDisplayFeature,
    AnthropicThinkingFeature, AnthropicThinkingType, AnthropicTokenLimitFeature,
    AnthropicToolChoice, AnthropicToolChoiceFeature, AnthropicWebSearchFeature,
    AnthropicWebSearchOptions, ResolvedAnthropic,
};
pub use endpoint::{ApiFormat, Endpoint};
pub use gemini::{
    GeminiBoolFeature, GeminiFeatures, GeminiFloatRangeFeature, GeminiFunctionCallingMode,
    GeminiFunctionCallingModeFeature, GeminiIntRangeFeature, GeminiMediaResolution,
    GeminiMediaResolutionFeature, GeminiOptions, GeminiRequest, GeminiSeedFeature,
    GeminiServiceTier, GeminiServiceTierFeature, GeminiStopSequencesFeature,
    GeminiThinkingBudgetFeature, GeminiThinkingLevel, GeminiThinkingLevelFeature,
    GeminiTokenLimitFeature, ResolvedGemini,
};
pub use model_error::ModelError;
pub use model_request::ModelRequest;
pub use openai_chat::{
    OpenaiBoolFeature, OpenaiChatFeatures, OpenaiChatOptions, OpenaiChatRequest,
    OpenaiFloatRangeFeature, OpenaiIntRangeFeature, OpenaiPromptCacheMode,
    OpenaiPromptCacheOptions, OpenaiPromptCacheOptionsFeature, OpenaiPromptCacheRetention,
    OpenaiPromptCacheRetentionFeature, OpenaiPromptCacheTtl, OpenaiReasoningEffort,
    OpenaiReasoningEffortFeature, OpenaiSearchContextSize, OpenaiServiceTier,
    OpenaiServiceTierFeature, OpenaiStopFeature, OpenaiThinkingFeature, OpenaiThinkingType,
    OpenaiTokenLimitFeature, OpenaiToolChoice, OpenaiToolChoiceFeature, OpenaiVerbosity,
    OpenaiVerbosityFeature, OpenaiWebSearchOptions, OpenaiWebSearchOptionsFeature,
    ResolvedOpenaiChat,
};
pub use openai_responses::{
    OpenaiReasoningContext, OpenaiReasoningContextFeature, OpenaiReasoningMode,
    OpenaiReasoningModeFeature, OpenaiReasoningSummary, OpenaiReasoningSummaryFeature,
    OpenaiResponsesFeatures, OpenaiResponsesOptions, OpenaiResponsesPromptCacheOptions,
    OpenaiResponsesPromptCacheOptionsFeature, OpenaiResponsesPromptCacheTtl,
    OpenaiResponsesRequest, OpenaiResponsesServiceTier, OpenaiResponsesServiceTierFeature,
    ResolvedOpenaiResponses,
};
pub use request_options::{RequestOptions, WebSearchMode};
