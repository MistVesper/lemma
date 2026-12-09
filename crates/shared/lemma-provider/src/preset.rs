use lemma_model::ApiFormat;

use crate::preset_models;
use crate::provider_model::ProviderModel;
use crate::provider_row::ProviderRow;

pub(crate) struct PredefinedProvider {
    pub(crate) identifier: &'static str,
    pub(crate) vendor: &'static str,
    pub(crate) name: &'static str,
    pub(crate) api_format: ApiFormat,
    pub(crate) base_url: &'static str,
    pub(crate) models: fn() -> Vec<ProviderModel>,
}

const CATALOG: &[PredefinedProvider] = &[
    PredefinedProvider {
        identifier: "openai-responses",
        vendor: "openai",
        name: "OpenAI (Responses)",
        api_format: ApiFormat::OpenAiResponses,
        base_url: "https://api.openai.com/v1",
        models: preset_models::openai_responses_models,
    },
    PredefinedProvider {
        identifier: "openai-chat",
        vendor: "openai",
        name: "OpenAI (Chat Completions)",
        api_format: ApiFormat::OpenAiCompatible,
        base_url: "https://api.openai.com/v1",
        models: preset_models::openai_chat_models,
    },
    PredefinedProvider {
        identifier: "anthropic",
        vendor: "anthropic",
        name: "Anthropic",
        api_format: ApiFormat::Anthropic,
        base_url: "https://api.anthropic.com",
        models: preset_models::anthropic_models,
    },
    PredefinedProvider {
        identifier: "gemini",
        vendor: "google",
        name: "Google Gemini",
        api_format: ApiFormat::Gemini,
        base_url: "https://generativelanguage.googleapis.com",
        models: preset_models::gemini_models,
    },
    PredefinedProvider {
        identifier: "deepseek-anthropic",
        vendor: "deepseek",
        name: "DeepSeek (Anthropic)",
        api_format: ApiFormat::Anthropic,
        base_url: "https://api.deepseek.com/anthropic",
        models: preset_models::deepseek_anthropic_models,
    },
    PredefinedProvider {
        identifier: "deepseek-chat",
        vendor: "deepseek",
        name: "DeepSeek (Chat Completions)",
        api_format: ApiFormat::OpenAiCompatible,
        base_url: "https://api.deepseek.com",
        models: preset_models::deepseek_chat_models,
    },
    PredefinedProvider {
        identifier: "glm-chat",
        vendor: "glm",
        name: "Zhipu GLM",
        api_format: ApiFormat::OpenAiCompatible,
        base_url: "https://open.bigmodel.cn/api/paas/v4",
        models: preset_models::glm_chat_models,
    },
    PredefinedProvider {
        identifier: "kimi-chat",
        vendor: "kimi",
        name: "Moonshot Kimi",
        api_format: ApiFormat::OpenAiCompatible,
        base_url: "https://api.moonshot.cn/v1",
        models: preset_models::kimi_chat_models,
    },
];

pub(crate) fn catalog() -> &'static [PredefinedProvider] {
    CATALOG
}

pub(crate) fn find(identifier: &str) -> Option<&'static PredefinedProvider> {
    CATALOG.iter().find(|p| p.identifier == identifier)
}

pub(crate) fn catalog_index(identifier: &str) -> Option<usize> {
    CATALOG.iter().position(|p| p.identifier == identifier)
}

impl PredefinedProvider {
    pub(crate) fn default_models(&self) -> Vec<ProviderModel> {
        (self.models)()
    }

    pub(crate) fn is_modified(&self, row: &ProviderRow) -> bool {
        row.name != self.name
            || row.base_url != self.base_url
            || !row.api_path.is_empty()
            || !row.models_path.is_empty()
            || row.models != self.default_models()
    }
}
