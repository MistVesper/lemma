//! Model interface between the agent loop and model adapters: the request
//! one step sends, the stream it receives, and the contracts that bind a
//! provider endpoint to an adapter. It performs no IO.

mod adapter;
mod endpoint;
mod model_error;
mod model_request;
mod openai_chat;
mod request_options;

pub use adapter::{Adapter, BoxEventStream, Connector};
pub use endpoint::{ApiFormat, Endpoint};
pub use model_error::ModelError;
pub use model_request::ModelRequest;
pub use openai_chat::{
    OpenaiBoolFeature, OpenaiChatFeatures, OpenaiChatOptions, OpenaiChatRequest,
    OpenaiFloatRangeFeature, OpenaiIntRangeFeature, OpenaiPromptCacheMode,
    OpenaiPromptCacheOptions, OpenaiPromptCacheOptionsFeature, OpenaiPromptCacheRetention,
    OpenaiPromptCacheRetentionFeature, OpenaiPromptCacheTtl, OpenaiReasoningEffort,
    OpenaiReasoningEffortFeature, OpenaiSearchContextSize, OpenaiServiceTier,
    OpenaiServiceTierFeature, OpenaiStopFeature, OpenaiThinkingFeature, OpenaiThinkingType,
    OpenaiTokenLimitFeature, OpenaiVerbosity, OpenaiVerbosityFeature, OpenaiWebSearchOptions,
    OpenaiWebSearchOptionsFeature, ResolvedOpenaiChat,
};
pub use request_options::{RequestOptions, WebSearchMode};
