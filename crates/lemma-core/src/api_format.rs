use serde::{Deserialize, Serialize};

/// API format of a provider endpoint, selecting the adapter that speaks it. Variants are declared
/// in the canonical order, in which every list of formats or endpoints is sorted.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash, Serialize, Deserialize)]
#[serde(rename_all = "kebab-case")]
#[cfg_attr(feature = "ts", derive(ts_rs::TS))]
#[cfg_attr(feature = "uniffi", derive(uniffi::Enum))]
pub enum ApiFormat {
    /// OpenAI Responses API.
    #[serde(rename = "openai-responses")]
    OpenAiResponses,
    /// OpenAI Chat Completions and compatible APIs.
    #[serde(rename = "openai-chat-completions")]
    OpenAiChatCompletions,
    /// Anthropic Messages API.
    AnthropicMessages,
    /// Google Generative AI API (`generateContent`).
    GoogleGenerativeAi,
}

impl ApiFormat {
    /// Every format in canonical order.
    pub const ALL: [Self; 4] = [
        Self::OpenAiResponses,
        Self::OpenAiChatCompletions,
        Self::AnthropicMessages,
        Self::GoogleGenerativeAi,
    ];

    /// Wire string stored for this format: `"openai-responses"`,
    /// `"openai-chat-completions"`, `"anthropic-messages"`, or `"google-generative-ai"`.
    #[must_use]
    pub const fn as_str(self) -> &'static str {
        match self {
            Self::OpenAiResponses => "openai-responses",
            Self::OpenAiChatCompletions => "openai-chat-completions",
            Self::AnthropicMessages => "anthropic-messages",
            Self::GoogleGenerativeAi => "google-generative-ai",
        }
    }

    /// Parses a stored format string, returning `None` when unknown.
    #[must_use]
    pub fn parse(s: &str) -> Option<Self> {
        match s {
            "openai-responses" => Some(Self::OpenAiResponses),
            "openai-chat-completions" => Some(Self::OpenAiChatCompletions),
            "anthropic-messages" => Some(Self::AnthropicMessages),
            "google-generative-ai" => Some(Self::GoogleGenerativeAi),
            _ => None,
        }
    }
}

#[cfg(test)]
mod tests {
    use super::ApiFormat;

    #[test]
    fn api_format_wire_encodings_round_trip() -> Result<(), serde_json::Error> {
        for (format, expected) in [
            (ApiFormat::OpenAiResponses, "openai-responses"),
            (ApiFormat::OpenAiChatCompletions, "openai-chat-completions"),
            (ApiFormat::AnthropicMessages, "anthropic-messages"),
            (ApiFormat::GoogleGenerativeAi, "google-generative-ai"),
        ] {
            let wire = format.as_str();
            assert_eq!(wire, expected, "wire string for {format:?}");
            assert_eq!(
                serde_json::to_value(format)?,
                expected,
                "serde string for {format:?}"
            );
            assert_eq!(
                ApiFormat::parse(wire),
                Some(format),
                "round-trip for {wire}"
            );
        }
        assert_eq!(ApiFormat::parse("bogus"), None, "unknown api format");
        Ok(())
    }

    #[test]
    fn formats_sort_in_the_canonical_order() {
        assert!(ApiFormat::OpenAiResponses < ApiFormat::OpenAiChatCompletions);
        assert!(ApiFormat::OpenAiChatCompletions < ApiFormat::AnthropicMessages);
        assert!(ApiFormat::AnthropicMessages < ApiFormat::GoogleGenerativeAi);

        let mut formats = ApiFormat::ALL;
        formats.reverse();
        formats.sort_unstable();
        assert_eq!(formats, ApiFormat::ALL);
    }
}
