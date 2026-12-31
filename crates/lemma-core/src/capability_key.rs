use serde::{Deserialize, Serialize};

/// Canonical key of a static capability mounted on a model.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
#[cfg_attr(feature = "ts", derive(ts_rs::TS))]
#[cfg_attr(feature = "uniffi", derive(uniffi::Enum))]
pub enum CapabilityKey {
    /// Function tool calling.
    Tools,
    /// Image attachments in user messages.
    ImageInput,
    /// Audio attachments in user messages.
    AudioInput,
    /// Video attachments in user messages.
    VideoInput,
    /// Document/file attachments in user messages.
    FileInput,
    /// Sends system prompt under `"developer"` role (OpenAI Chat).
    DeveloperRole,
    /// Requests `stream_options.include_usage` when streaming (OpenAI Chat).
    StreamIncludeUsage,
    /// Sends session ID as `prompt_cache_key` (OpenAI Chat / Responses).
    PromptCacheKey,
    /// Requests `reasoning.encrypted_content` for multi-turn replay (OpenAI Responses).
    EncryptedReasoning,
    /// Mounts DeepSeek server-side web search and URL reading tools.
    DeepseekWebSearch,
    /// Mounts GLM server-side web search tool.
    GlmWebSearch,
    /// Mounts Gemini Google Search grounding tool.
    GoogleSearch,
    /// Mounts Gemini URL context grounding tool.
    UrlContext,
    /// Replays reasoning on every assistant message, as an empty string or block when the
    /// message has none (OpenAI Chat / Anthropic endpoints of DeepSeek and Kimi).
    AlwaysReplayReasoning,
    /// Lets the provider drop thinking blocks whose conversation prefix changed instead of
    /// rejecting the request (Anthropic).
    ThinkingBlockBinding,
    /// Accepts instructions as messages between conversation turns.
    InlineInstructions,
}

impl CapabilityKey {
    /// Every capability key in declaration order.
    pub const ALL: [Self; 16] = [
        Self::Tools,
        Self::ImageInput,
        Self::AudioInput,
        Self::VideoInput,
        Self::FileInput,
        Self::DeveloperRole,
        Self::StreamIncludeUsage,
        Self::PromptCacheKey,
        Self::EncryptedReasoning,
        Self::DeepseekWebSearch,
        Self::GlmWebSearch,
        Self::GoogleSearch,
        Self::UrlContext,
        Self::AlwaysReplayReasoning,
        Self::ThinkingBlockBinding,
        Self::InlineInstructions,
    ];

    /// Canonical `snake_case` identifier used on the wire and in stored and preset JSON files.
    #[must_use]
    pub const fn as_str(self) -> &'static str {
        match self {
            Self::Tools => "tools",
            Self::ImageInput => "image_input",
            Self::AudioInput => "audio_input",
            Self::VideoInput => "video_input",
            Self::FileInput => "file_input",
            Self::DeveloperRole => "developer_role",
            Self::StreamIncludeUsage => "stream_include_usage",
            Self::PromptCacheKey => "prompt_cache_key",
            Self::EncryptedReasoning => "encrypted_reasoning",
            Self::DeepseekWebSearch => "deepseek_web_search",
            Self::GlmWebSearch => "glm_web_search",
            Self::GoogleSearch => "google_search",
            Self::UrlContext => "url_context",
            Self::AlwaysReplayReasoning => "always_replay_reasoning",
            Self::ThinkingBlockBinding => "thinking_block_binding",
            Self::InlineInstructions => "inline_instructions",
        }
    }

    /// Parses a canonical `snake_case` key string; `None` for an unknown key.
    #[must_use]
    pub fn parse(raw: &str) -> Option<Self> {
        Self::ALL.into_iter().find(|key| key.as_str() == raw)
    }
}

#[cfg(test)]
mod tests {
    use crate::param_catalog_data::CAPABILITY_CATALOG;

    use super::CapabilityKey;

    #[test]
    fn every_key_parses_and_serializes_as_its_canonical_string() -> Result<(), serde_json::Error> {
        for key in CapabilityKey::ALL {
            assert_eq!(CapabilityKey::parse(key.as_str()), Some(key), "{key:?}");
            assert_eq!(serde_json::to_value(key)?, key.as_str(), "{key:?}");
        }
        assert_eq!(CapabilityKey::parse("nonexistent"), None);
        Ok(())
    }

    #[test]
    fn every_key_is_offered_by_an_api_format() {
        for key in CapabilityKey::ALL {
            assert!(
                CAPABILITY_CATALOG.iter().any(|entry| entry.key == key),
                "{key:?}"
            );
        }
    }
}
