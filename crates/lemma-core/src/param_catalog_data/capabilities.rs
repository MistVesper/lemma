use crate::api_format::ApiFormat::{
    self, AnthropicMessages as AN, GoogleGenerativeAi as GE, OpenAiChatCompletions as OC,
    OpenAiResponses as OR,
};
use crate::model_param::ParamSurface::{self, Capability as SC, Web as SW};
use crate::param_catalog_data::CapabilityCatalogEntry;

const fn cap(
    api_format: ApiFormat,
    key: &'static str,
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
    cap(OC, "tools", SC, "tools[].function", &[]),
    cap(
        OC,
        "developer_role",
        SC,
        "messages[0].role: \"developer\"",
        &["openai"],
    ),
    cap(
        OC,
        "stream_include_usage",
        SC,
        "stream_options.include_usage",
        &[],
    ),
    cap(
        OC,
        "prompt_cache_key",
        SC,
        "prompt_cache_key",
        &["openai", "kimi"],
    ),
    cap(
        OC,
        "always_replay_reasoning",
        SC,
        "messages[].reasoning_content: \"\"",
        &["deepseek", "kimi"],
    ),
    cap(
        OC,
        "inline_instructions",
        SC,
        "messages[].role: \"developer\" | \"system\"",
        &[],
    ),
    cap(OC, "image_input", SC, "messages[].content[].image_url", &[]),
    cap(
        OC,
        "audio_input",
        SC,
        "messages[].content[].input_audio",
        &["openai", "qwen"],
    ),
    cap(
        OC,
        "file_input",
        SC,
        "messages[].content[].file",
        &["openai"],
    ),
    cap(
        OC,
        "video_input",
        SC,
        "messages[].content[].video_url",
        &["kimi", "qwen", "glm"],
    ),
    cap(
        OC,
        "deepseek_web_search",
        SW,
        "tools[].type: \"deepseek_web_search\"",
        &["deepseek"],
    ),
    cap(
        OC,
        "glm_web_search",
        SW,
        "tools[].type: \"web_search\"",
        &["glm"],
    ),
    cap(OR, "tools", SC, "tools[].type: \"function\"", &[]),
    cap(
        OR,
        "encrypted_reasoning",
        SC,
        "include[]: \"reasoning.encrypted_content\"",
        &[],
    ),
    cap(OR, "prompt_cache_key", SC, "prompt_cache_key", &[]),
    cap(
        OR,
        "inline_instructions",
        SC,
        "input[].role: \"developer\"",
        &[],
    ),
    cap(OR, "image_input", SC, "input[].content[].input_image", &[]),
    cap(OR, "file_input", SC, "input[].content[].input_file", &[]),
    cap(AN, "tools", SC, "tools[]", &[]),
    cap(
        AN,
        "always_replay_reasoning",
        SC,
        "messages[].content[].type: \"thinking\"",
        &["deepseek"],
    ),
    cap(
        AN,
        "thinking_block_binding",
        SC,
        "thinking.block_binding.prefix_mismatch_behavior: \"drop_block\"",
        &["anthropic"],
    ),
    cap(
        AN,
        "inline_instructions",
        SC,
        "messages[].role: \"system\"",
        &[],
    ),
    cap(
        AN,
        "image_input",
        SC,
        "messages[].content[].type: \"image\"",
        &[],
    ),
    cap(
        AN,
        "file_input",
        SC,
        "messages[].content[].type: \"document\"",
        &[],
    ),
    cap(
        AN,
        "deepseek_web_search",
        SW,
        "tools[].type: \"deepseek_web_search\"",
        &["deepseek"],
    ),
    cap(GE, "tools", SC, "tools[].functionDeclarations", &[]),
    cap(GE, "image_input", SC, "contents[].parts[].inlineData", &[]),
    cap(GE, "audio_input", SC, "contents[].parts[].inlineData", &[]),
    cap(GE, "file_input", SC, "contents[].parts[].inlineData", &[]),
    cap(GE, "video_input", SC, "contents[].parts[].inlineData", &[]),
    cap(GE, "google_search", SW, "tools[].googleSearch", &[]),
    cap(GE, "url_context", SW, "tools[].urlContext", &[]),
];

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn capability_constructor_populates_fields() {
        let item = cap(OC, "tools", SC, "tools[]", &["openai"]);
        assert_eq!(item.key, "tools");
        assert_eq!(item.wire, "tools[]");
        assert_eq!(item.vendors, &["openai"]);
    }
}
