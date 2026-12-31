use crate::api_format::ApiFormat::{
    self, AnthropicMessages as AN, GoogleGenerativeAi as GE, OpenAiChatCompletions as OC,
    OpenAiResponses as OR,
};
use crate::capability_key::CapabilityKey::{self, self as K};
use crate::model_param::ParamSurface::{self, Capability as SC, Web as SW};
use crate::param_catalog_data::CapabilityCatalogEntry;

const fn cap(
    api_format: ApiFormat,
    key: CapabilityKey,
    surface: ParamSurface,
    wire: &'static str,
    vendors: &'static [&'static str],
) -> CapabilityCatalogEntry {
    CapabilityCatalogEntry {
        api_format,
        key,
        surface,
        wire,
        vendors,
    }
}

pub(super) const ENTRIES: &[CapabilityCatalogEntry] = &[
    cap(OC, K::Tools, SC, "tools[].function", &[]),
    cap(
        OC,
        K::DeveloperRole,
        SC,
        "messages[0].role: \"developer\"",
        &["openai"],
    ),
    cap(
        OC,
        K::StreamIncludeUsage,
        SC,
        "stream_options.include_usage",
        &[],
    ),
    cap(
        OC,
        K::PromptCacheKey,
        SC,
        "prompt_cache_key",
        &["openai", "kimi"],
    ),
    cap(
        OC,
        K::AlwaysReplayReasoning,
        SC,
        "messages[].reasoning_content: \"\"",
        &["deepseek", "kimi"],
    ),
    cap(
        OC,
        K::InlineInstructions,
        SC,
        "messages[].role: \"developer\" | \"system\"",
        &[],
    ),
    cap(OC, K::ImageInput, SC, "messages[].content[].image_url", &[]),
    cap(
        OC,
        K::AudioInput,
        SC,
        "messages[].content[].input_audio",
        &["openai", "qwen"],
    ),
    cap(
        OC,
        K::FileInput,
        SC,
        "messages[].content[].file",
        &["openai"],
    ),
    cap(
        OC,
        K::VideoInput,
        SC,
        "messages[].content[].video_url",
        &["kimi", "qwen", "glm"],
    ),
    cap(
        OC,
        K::DeepseekWebSearch,
        SW,
        "tools[].type: \"deepseek_web_search\"",
        &["deepseek"],
    ),
    cap(
        OC,
        K::GlmWebSearch,
        SW,
        "tools[].type: \"web_search\"",
        &["glm"],
    ),
    cap(OR, K::Tools, SC, "tools[].type: \"function\"", &[]),
    cap(
        OR,
        K::EncryptedReasoning,
        SC,
        "include[]: \"reasoning.encrypted_content\"",
        &[],
    ),
    cap(OR, K::PromptCacheKey, SC, "prompt_cache_key", &[]),
    cap(
        OR,
        K::InlineInstructions,
        SC,
        "input[].role: \"developer\"",
        &[],
    ),
    cap(OR, K::ImageInput, SC, "input[].content[].input_image", &[]),
    cap(OR, K::FileInput, SC, "input[].content[].input_file", &[]),
    cap(AN, K::Tools, SC, "tools[]", &[]),
    cap(
        AN,
        K::AlwaysReplayReasoning,
        SC,
        "messages[].content[].type: \"thinking\"",
        &["deepseek"],
    ),
    cap(
        AN,
        K::ThinkingBlockBinding,
        SC,
        "thinking.block_binding.prefix_mismatch_behavior: \"drop_block\"",
        &["anthropic"],
    ),
    cap(
        AN,
        K::InlineInstructions,
        SC,
        "messages[].role: \"system\"",
        &[],
    ),
    cap(
        AN,
        K::ImageInput,
        SC,
        "messages[].content[].type: \"image\"",
        &[],
    ),
    cap(
        AN,
        K::FileInput,
        SC,
        "messages[].content[].type: \"document\"",
        &[],
    ),
    cap(
        AN,
        K::DeepseekWebSearch,
        SW,
        "tools[].type: \"deepseek_web_search\"",
        &["deepseek"],
    ),
    cap(GE, K::Tools, SC, "tools[].functionDeclarations", &[]),
    cap(GE, K::ImageInput, SC, "contents[].parts[].inlineData", &[]),
    cap(GE, K::AudioInput, SC, "contents[].parts[].inlineData", &[]),
    cap(GE, K::FileInput, SC, "contents[].parts[].inlineData", &[]),
    cap(GE, K::VideoInput, SC, "contents[].parts[].inlineData", &[]),
    cap(GE, K::GoogleSearch, SW, "tools[].googleSearch", &[]),
    cap(GE, K::UrlContext, SW, "tools[].urlContext", &[]),
];

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn capability_constructor_populates_fields() {
        let item = cap(OC, K::Tools, SC, "tools[]", &["openai"]);
        assert_eq!(item.key, K::Tools);
        assert_eq!(item.wire, "tools[]");
        assert_eq!(item.vendors, &["openai"]);
    }
}
