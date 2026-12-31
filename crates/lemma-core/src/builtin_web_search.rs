use crate::api_format::ApiFormat;
use crate::capability_key::CapabilityKey;
use crate::model_param::ParamSpec;
use crate::param_key::ParamKey;

/// A web search that the vendor of a model runs on its own servers.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum BuiltinWebSearch {
    /// OpenAI web search.
    OpenAi,
    /// Anthropic web search.
    Anthropic,
    /// DeepSeek web search and URL reading.
    DeepSeek,
    /// GLM web search.
    Glm,
    /// Gemini Google Search and URL context grounding.
    Gemini,
}

/// The built-in web search a model mounts, or `None` when `api_format` offers none of those
/// `capabilities` and `specs` declare.
#[must_use]
pub fn builtin_web_search(
    api_format: ApiFormat,
    capabilities: &[CapabilityKey],
    specs: &[ParamSpec],
) -> Option<BuiltinWebSearch> {
    let mounts = |key: ParamKey| specs.iter().any(|spec| spec.key == key.as_str());
    let deepseek = capabilities
        .contains(&CapabilityKey::DeepseekWebSearch)
        .then_some(BuiltinWebSearch::DeepSeek);
    match api_format {
        ApiFormat::OpenAiChatCompletions => mounts(ParamKey::WebSearchContextSize)
            .then_some(BuiltinWebSearch::OpenAi)
            .or(deepseek)
            .or(capabilities
                .contains(&CapabilityKey::GlmWebSearch)
                .then_some(BuiltinWebSearch::Glm)),
        ApiFormat::OpenAiResponses => {
            mounts(ParamKey::WebSearchContextSize).then_some(BuiltinWebSearch::OpenAi)
        }
        ApiFormat::AnthropicMessages => mounts(ParamKey::WebSearchMaxUses)
            .then_some(BuiltinWebSearch::Anthropic)
            .or(deepseek),
        ApiFormat::GoogleGenerativeAi => (capabilities.contains(&CapabilityKey::GoogleSearch)
            || capabilities.contains(&CapabilityKey::UrlContext))
        .then_some(BuiltinWebSearch::Gemini),
    }
}
