use lemma_model::{
    AnthropicBoolFeature, AnthropicFeatures, AnthropicRequest, AnthropicTokenLimitFeature,
    ApiFormat, OpenaiBoolFeature, OpenaiChatFeatures, OpenaiChatRequest, OpenaiResponsesFeatures,
    OpenaiResponsesRequest, RequestOptions, WebSearchMode,
};
use serde::{Deserialize, Serialize};

pub(crate) struct ResolvedTurn {
    pub(crate) tool_calling: bool,
    pub(crate) thinking_enabled: bool,
    pub(crate) local_web_search: bool,
    pub(crate) openai_chat: OpenaiChatRequest,
    pub(crate) openai_responses: OpenaiResponsesRequest,
    pub(crate) anthropic: AnthropicRequest,
}

/// Format-scoped Layer-1 capability declarations stored on a [`ProviderModel`].
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(tag = "format", rename_all = "snake_case")]
pub enum ModelFeatures {
    /// OpenAI Chat Completions wire-field features.
    OpenaiChat(Box<OpenaiChatFeatures>),
    /// OpenAI Responses wire-field features.
    OpenaiResponses(Box<OpenaiResponsesFeatures>),
    /// Anthropic Messages wire-field features.
    Anthropic(Box<AnthropicFeatures>),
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
            ApiFormat::OpenAiResponses => Self::OpenaiResponses(Box::default()),
            ApiFormat::Anthropic => Self::Anthropic(Box::default()),
            ApiFormat::Gemini => Self::Gemini { tools: false },
        }
    }

    /// Fallback capabilities for a model id not listed on the provider.
    #[must_use]
    pub fn unlisted(api_format: ApiFormat) -> Self {
        Self::basic(api_format, true)
    }

    fn basic(api_format: ApiFormat, tools: bool) -> Self {
        let stream_on = Some(OpenaiBoolFeature {
            default_value: Some(true),
        });
        match api_format {
            ApiFormat::OpenAiCompatible => Self::OpenaiChat(Box::new(OpenaiChatFeatures {
                tools,
                stream_include_usage: true,
                stream: stream_on,
                ..Default::default()
            })),
            ApiFormat::OpenAiResponses => {
                Self::OpenaiResponses(Box::new(OpenaiResponsesFeatures {
                    tools,
                    stream: stream_on,
                    store: Some(OpenaiBoolFeature {
                        default_value: Some(false),
                    }),
                    ..Default::default()
                }))
            }
            ApiFormat::Anthropic => Self::Anthropic(Box::new(AnthropicFeatures {
                tools,
                stream: Some(AnthropicBoolFeature {
                    default_value: Some(true),
                }),
                max_tokens: Some(AnthropicTokenLimitFeature {
                    max: 32_768,
                    default_value: Some(32_768),
                }),
                ..Default::default()
            })),
            ApiFormat::Gemini => Self::Gemini { tools },
        }
    }

    /// Coerces mismatched format variants to `api_format` while preserving `tools`.
    #[must_use]
    pub fn normalize(self, api_format: ApiFormat) -> Self {
        match (&self, api_format) {
            (Self::OpenaiChat(_), ApiFormat::OpenAiCompatible)
            | (Self::OpenaiResponses(_), ApiFormat::OpenAiResponses)
            | (Self::Anthropic(_), ApiFormat::Anthropic)
            | (Self::Gemini { .. }, ApiFormat::Gemini) => self,
            _ => Self::basic(api_format, self.tools()),
        }
    }

    /// Whether function tool calling is enabled on this model.
    #[must_use]
    pub fn tools(&self) -> bool {
        match self {
            Self::OpenaiChat(chat) => chat.tools,
            Self::OpenaiResponses(resp) => resp.tools,
            Self::Anthropic(anth) => anth.tools,
            Self::Gemini { tools } => *tools,
        }
    }

    pub(crate) fn resolve_turn(
        &self,
        web_search_mode: WebSearchMode,
        options: &RequestOptions,
    ) -> ResolvedTurn {
        let allow_local = !matches!(web_search_mode, WebSearchMode::Off | WebSearchMode::Builtin);
        match self {
            Self::OpenaiChat(chat) => {
                let raw = match options {
                    RequestOptions::OpenaiChat(opts) => Some(opts.as_ref()),
                    _ => None,
                };
                let resolved = chat.resolve(web_search_mode, raw);
                ResolvedTurn {
                    tool_calling: resolved.tool_calling,
                    thinking_enabled: resolved.thinking_enabled,
                    local_web_search: allow_local && !resolved.builtin_web_search,
                    openai_chat: resolved.request,
                    openai_responses: OpenaiResponsesRequest::default(),
                    anthropic: AnthropicRequest::default(),
                }
            }
            Self::OpenaiResponses(resp) => {
                let raw = match options {
                    RequestOptions::OpenaiResponses(opts) => Some(opts.as_ref()),
                    _ => None,
                };
                let resolved = resp.resolve(web_search_mode, raw);
                ResolvedTurn {
                    tool_calling: resolved.tool_calling,
                    thinking_enabled: resolved.thinking_enabled,
                    local_web_search: allow_local && !resolved.builtin_web_search,
                    openai_chat: OpenaiChatRequest::default(),
                    openai_responses: resolved.request,
                    anthropic: AnthropicRequest::default(),
                }
            }
            Self::Anthropic(anth) => {
                let raw = match options {
                    RequestOptions::Anthropic(opts) => Some(opts.as_ref()),
                    _ => None,
                };
                let resolved = anth.resolve(web_search_mode, raw);
                ResolvedTurn {
                    tool_calling: resolved.tool_calling,
                    thinking_enabled: resolved.thinking_enabled,
                    local_web_search: allow_local && !resolved.builtin_web_search,
                    openai_chat: OpenaiChatRequest::default(),
                    openai_responses: OpenaiResponsesRequest::default(),
                    anthropic: resolved.request,
                }
            }
            Self::Gemini { tools } => ResolvedTurn {
                tool_calling: *tools,
                thinking_enabled: *tools,
                local_web_search: allow_local,
                openai_chat: OpenaiChatRequest::default(),
                openai_responses: OpenaiResponsesRequest::default(),
                anthropic: AnthropicRequest::default(),
            },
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
        Self {
            id: id.to_owned(),
            name: id.to_owned(),
            enabled: true,
            context_window: None,
            vendor: String::new(),
            release_date: String::new(),
            features: ModelFeatures::basic(api_format, tools),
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
