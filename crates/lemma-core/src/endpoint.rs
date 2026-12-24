use serde::{Deserialize, Serialize};

/// API format of a provider, selecting the adapter that speaks it.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[serde(rename_all = "kebab-case")]
#[cfg_attr(feature = "ts", derive(ts_rs::TS))]
#[cfg_attr(feature = "uniffi", derive(uniffi::Enum))]
pub enum ApiFormat {
    /// OpenAI Chat Completions and compatible APIs.
    #[serde(rename = "openai-chat-completions")]
    OpenAiChatCompletions,
    /// OpenAI Responses API.
    #[serde(rename = "openai-responses")]
    OpenAiResponses,
    /// Anthropic Messages API.
    AnthropicMessages,
    /// Google Generative AI API (`generateContent`).
    GoogleGenerativeAi,
}

impl ApiFormat {
    /// Wire string stored for this format: `"openai-chat-completions"`,
    /// `"openai-responses"`, `"anthropic-messages"`, or `"google-generative-ai"`.
    #[must_use]
    pub const fn as_str(self) -> &'static str {
        match self {
            Self::OpenAiChatCompletions => "openai-chat-completions",
            Self::OpenAiResponses => "openai-responses",
            Self::AnthropicMessages => "anthropic-messages",
            Self::GoogleGenerativeAi => "google-generative-ai",
        }
    }

    /// Parses a stored format string, returning `None` when unknown.
    #[must_use]
    pub fn parse(s: &str) -> Option<Self> {
        match s {
            "openai-chat-completions" => Some(Self::OpenAiChatCompletions),
            "openai-responses" => Some(Self::OpenAiResponses),
            "anthropic-messages" => Some(Self::AnthropicMessages),
            "google-generative-ai" => Some(Self::GoogleGenerativeAi),
            _ => None,
        }
    }
}

/// Connection details of one provider, with its API key in plaintext.
#[derive(Debug, Clone)]
pub struct Endpoint {
    /// API format.
    pub api_format: ApiFormat,
    /// Base URL in the form the vendor SDK takes; empty selects the vendor default.
    pub base_url: String,
    /// Plaintext API key; empty sends no credentials.
    pub api_key: String,
    /// Generation path override; empty selects the format default.
    pub api_path: String,
    /// Model-list path override; empty selects the format default.
    pub models_path: String,
}

#[cfg(test)]
mod tests {
    use super::ApiFormat;

    #[test]
    fn api_format_wire_encodings_round_trip() -> Result<(), serde_json::Error> {
        for (format, expected) in [
            (ApiFormat::OpenAiChatCompletions, "openai-chat-completions"),
            (ApiFormat::OpenAiResponses, "openai-responses"),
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
}
