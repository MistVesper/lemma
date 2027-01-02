use crate::api_format::ApiFormat::{
    self, AnthropicMessages as AN, GoogleGenerativeAi as GE, OpenAiChatCompletions as OC,
    OpenAiResponses as OR,
};
use crate::capability_key::CapabilityKey::{self, self as K};
use crate::extension_scope::CatalogScope::{self, Standard, Vendors};
use crate::known_vendor::KnownVendor::{Anthropic, Deepseek, Glm, Kimi, Openai, Qwen};
use crate::model_param::ParamSurface::{self, Capability as SC, Web as SW};
use crate::param_catalog_data::CapabilityCatalogEntry;

const fn cap(
    api_format: ApiFormat,
    key: CapabilityKey,
    surface: ParamSurface,
    wire: &'static str,
    scope: CatalogScope,
) -> CapabilityCatalogEntry {
    CapabilityCatalogEntry {
        api_format,
        key,
        surface,
        wire,
        scope,
    }
}

pub(super) const ENTRIES: &[CapabilityCatalogEntry] = &[
    cap(OC, K::Tools, SC, "tools[].function", Standard),
    cap(
        OC,
        K::DeveloperRole,
        SC,
        "messages[0].role: \"developer\"",
        Vendors(&[Openai]),
    ),
    cap(
        OC,
        K::StreamIncludeUsage,
        SC,
        "stream_options.include_usage",
        Standard,
    ),
    cap(
        OC,
        K::PromptCacheKey,
        SC,
        "prompt_cache_key",
        Vendors(&[Openai, Kimi]),
    ),
    cap(
        OC,
        K::AlwaysReplayReasoning,
        SC,
        "messages[].reasoning_content: \"\"",
        Vendors(&[Deepseek, Kimi]),
    ),
    cap(
        OC,
        K::InlineInstructions,
        SC,
        "messages[].role: \"developer\" | \"system\"",
        Standard,
    ),
    cap(
        OC,
        K::ImageInput,
        SC,
        "messages[].content[].image_url",
        Standard,
    ),
    cap(
        OC,
        K::AudioInput,
        SC,
        "messages[].content[].input_audio",
        Vendors(&[Openai, Qwen]),
    ),
    cap(
        OC,
        K::FileInput,
        SC,
        "messages[].content[].file",
        Vendors(&[Openai]),
    ),
    cap(
        OC,
        K::VideoInput,
        SC,
        "messages[].content[].video_url",
        Vendors(&[Kimi, Qwen, Glm]),
    ),
    cap(
        OC,
        K::DeepseekWebSearch,
        SW,
        "tools[].type: \"deepseek_web_search\"",
        Vendors(&[Deepseek]),
    ),
    cap(
        OC,
        K::GlmWebSearch,
        SW,
        "tools[].type: \"web_search\"",
        Vendors(&[Glm]),
    ),
    cap(OR, K::Tools, SC, "tools[].type: \"function\"", Standard),
    cap(
        OR,
        K::EncryptedReasoning,
        SC,
        "include[]: \"reasoning.encrypted_content\"",
        Standard,
    ),
    cap(OR, K::PromptCacheKey, SC, "prompt_cache_key", Standard),
    cap(
        OR,
        K::InlineInstructions,
        SC,
        "input[].role: \"developer\"",
        Standard,
    ),
    cap(
        OR,
        K::ImageInput,
        SC,
        "input[].content[].input_image",
        Standard,
    ),
    cap(
        OR,
        K::FileInput,
        SC,
        "input[].content[].input_file",
        Standard,
    ),
    cap(AN, K::Tools, SC, "tools[]", Standard),
    cap(
        AN,
        K::AlwaysReplayReasoning,
        SC,
        "messages[].content[].type: \"thinking\"",
        Vendors(&[Deepseek]),
    ),
    cap(
        AN,
        K::ThinkingBlockBinding,
        SC,
        "thinking.block_binding.prefix_mismatch_behavior: \"drop_block\"",
        Vendors(&[Anthropic]),
    ),
    cap(
        AN,
        K::InlineInstructions,
        SC,
        "messages[].role: \"system\"",
        Standard,
    ),
    cap(
        AN,
        K::ImageInput,
        SC,
        "messages[].content[].type: \"image\"",
        Standard,
    ),
    cap(
        AN,
        K::FileInput,
        SC,
        "messages[].content[].type: \"document\"",
        Standard,
    ),
    cap(
        AN,
        K::DeepseekWebSearch,
        SW,
        "tools[].type: \"deepseek_web_search\"",
        Vendors(&[Deepseek]),
    ),
    cap(GE, K::Tools, SC, "tools[].functionDeclarations", Standard),
    cap(
        GE,
        K::ImageInput,
        SC,
        "contents[].parts[].inlineData",
        Standard,
    ),
    cap(
        GE,
        K::AudioInput,
        SC,
        "contents[].parts[].inlineData",
        Standard,
    ),
    cap(
        GE,
        K::FileInput,
        SC,
        "contents[].parts[].inlineData",
        Standard,
    ),
    cap(
        GE,
        K::VideoInput,
        SC,
        "contents[].parts[].inlineData",
        Standard,
    ),
    cap(GE, K::GoogleSearch, SW, "tools[].googleSearch", Standard),
    cap(GE, K::UrlContext, SW, "tools[].urlContext", Standard),
];

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn capability_constructor_populates_fields() {
        let item = cap(OC, K::Tools, SC, "tools[]", Vendors(&[Openai]));
        assert_eq!(item.key, K::Tools);
        assert_eq!(item.wire, "tools[]");
        assert_eq!(item.scope, Vendors(&[Openai]));
    }
}
