use lemma_model::{
    ApiFormat, OpenaiChatFeatures, OpenaiChatRequest, RequestOptions, WebSearchMode,
};
use serde::{Deserialize, Serialize};

/// Format-scoped Layer-1 capability declarations stored on a [`ProviderModel`].
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(tag = "format", rename_all = "snake_case")]
pub enum ModelFeatures {
    /// OpenAI Chat Completions wire-field features.
    OpenaiChat(Box<OpenaiChatFeatures>),
    /// OpenAI Responses wire-field features.
    OpenaiResponses {
        /// Supports function tool declarations and tool-call history.
        tools: bool,
    },
    /// Anthropic Messages wire-field features.
    Anthropic {
        /// Supports function tool declarations and tool-call history.
        tools: bool,
    },
    /// Gemini `generateContent` wire-field features.
    Gemini {
        /// Supports function tool declarations and tool-call history.
        tools: bool,
    },
}

impl ModelFeatures {
    /// Empty Layer-1 feature set for a newly added model on `api_format`.
    #[must_use]
    pub fn default_for(api_format: ApiFormat) -> Self {
        match api_format {
            ApiFormat::OpenAiCompatible => Self::OpenaiChat(Box::default()),
            ApiFormat::OpenAiResponses => Self::OpenaiResponses { tools: false },
            ApiFormat::Anthropic => Self::Anthropic { tools: false },
            ApiFormat::Gemini => Self::Gemini { tools: false },
        }
    }

    /// Fallback capabilities for a model id not listed on the provider.
    #[must_use]
    pub fn unlisted(api_format: ApiFormat) -> Self {
        match api_format {
            ApiFormat::OpenAiCompatible => Self::OpenaiChat(Box::new(OpenaiChatFeatures {
                tools: true,
                stream_include_usage: true,
                ..Default::default()
            })),
            ApiFormat::OpenAiResponses => Self::OpenaiResponses { tools: true },
            ApiFormat::Anthropic => Self::Anthropic { tools: true },
            ApiFormat::Gemini => Self::Gemini { tools: true },
        }
    }

    /// Coerces mismatched format variants to `api_format` while preserving `tools`.
    #[must_use]
    pub fn normalize(self, api_format: ApiFormat) -> Self {
        match (&self, api_format) {
            (Self::OpenaiChat(_), ApiFormat::OpenAiCompatible)
            | (Self::OpenaiResponses { .. }, ApiFormat::OpenAiResponses)
            | (Self::Anthropic { .. }, ApiFormat::Anthropic)
            | (Self::Gemini { .. }, ApiFormat::Gemini) => self,
            _ => {
                let tools = self.tools();
                match api_format {
                    ApiFormat::OpenAiCompatible => Self::OpenaiChat(Box::new(OpenaiChatFeatures {
                        tools,
                        stream_include_usage: true,
                        ..Default::default()
                    })),
                    ApiFormat::OpenAiResponses => Self::OpenaiResponses { tools },
                    ApiFormat::Anthropic => Self::Anthropic { tools },
                    ApiFormat::Gemini => Self::Gemini { tools },
                }
            }
        }
    }

    /// Whether function tool calling is enabled on this model.
    #[must_use]
    pub fn tools(&self) -> bool {
        match self {
            Self::OpenaiChat(chat) => chat.tools,
            Self::OpenaiResponses { tools }
            | Self::Anthropic { tools }
            | Self::Gemini { tools } => *tools,
        }
    }

    pub(crate) fn resolve_turn(
        &self,
        web_search_mode: WebSearchMode,
        options: &RequestOptions,
    ) -> (bool, bool, bool, OpenaiChatRequest) {
        match self {
            Self::OpenaiChat(chat) => {
                let raw = match options {
                    RequestOptions::OpenaiChat(opts) => Some(opts.as_ref()),
                    RequestOptions::None => None,
                };
                let resolved = chat.resolve(web_search_mode, raw);
                let local_web =
                    !matches!(web_search_mode, WebSearchMode::Off | WebSearchMode::Builtin)
                        && !resolved.builtin_web_search;
                (
                    resolved.tool_calling,
                    resolved.thinking_enabled,
                    local_web,
                    resolved.request,
                )
            }
            Self::OpenaiResponses { tools }
            | Self::Anthropic { tools }
            | Self::Gemini { tools } => {
                let local_web =
                    !matches!(web_search_mode, WebSearchMode::Off | WebSearchMode::Builtin);
                (*tools, *tools, local_web, OpenaiChatRequest::default())
            }
        }
    }
}

/// One model entry configured on a provider.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct ProviderModel {
    /// Model identifier sent to the upstream API.
    pub id: String,
    /// Human-readable display name; defaults to `id` when blank.
    pub name: String,
    /// Whether this model is active in model pickers.
    pub enabled: bool,
    /// Maximum context window in tokens, when declared.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub context_window: Option<u32>,
    /// Vendor brand identifier for icon rendering, when declared.
    #[serde(default, skip_serializing_if = "String::is_empty")]
    pub vendor: String,
    /// Release date (`YYYY-MM-DD`), when declared.
    #[serde(default, skip_serializing_if = "String::is_empty")]
    pub release_date: String,
    /// Format-scoped Layer-1 capability configuration.
    pub features: ModelFeatures,
}

impl ProviderModel {
    /// Builds an enabled model with basic tool-calling configuration for `api_format`.
    #[must_use]
    pub fn simple(id: &str, api_format: ApiFormat, tools: bool) -> Self {
        let features = match api_format {
            ApiFormat::OpenAiCompatible => {
                ModelFeatures::OpenaiChat(Box::new(OpenaiChatFeatures {
                    tools,
                    stream_include_usage: true,
                    ..Default::default()
                }))
            }
            ApiFormat::OpenAiResponses => ModelFeatures::OpenaiResponses { tools },
            ApiFormat::Anthropic => ModelFeatures::Anthropic { tools },
            ApiFormat::Gemini => ModelFeatures::Gemini { tools },
        };
        Self {
            id: id.to_owned(),
            name: id.to_owned(),
            enabled: true,
            context_window: None,
            vendor: String::new(),
            release_date: String::new(),
            features,
        }
    }

    pub(crate) fn normalized(mut self, api_format: ApiFormat) -> Self {
        self.id = self.id.trim().to_owned();
        self.name = self.name.trim().to_owned();
        if self.name.is_empty() {
            self.name.clone_from(&self.id);
        }
        self.vendor = self.vendor.trim().to_owned();
        self.release_date = self.release_date.trim().to_owned();
        self.features = self.features.normalize(api_format);
        self
    }
}
