use serde::{Deserialize, Serialize};

use crate::provider::provider_service::WebFunction;

/// Built-in web search and fetch backend implementations.
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum WebProviderKind {
    /// Built-in HTTP fetcher without search.
    Native,
    /// Exa search and fetch API.
    Exa,
    /// DeepSeek search and fetch API.
    DeepSeek,
}

/// Built-in web search backend implementations.
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord)]
pub enum WebSearchKind {
    /// Exa search API.
    Exa,
    /// DeepSeek search API.
    DeepSeek,
}

impl WebProviderKind {
    pub(crate) fn name(self) -> &'static str {
        match self {
            Self::Native => "Native",
            Self::Exa => "Exa",
            Self::DeepSeek => "DeepSeek",
        }
    }

    pub(crate) fn base_url(self) -> &'static str {
        match self {
            Self::Native => "",
            Self::Exa => "https://api.exa.ai",
            Self::DeepSeek => "https://api.deepseek.com",
        }
    }

    pub(crate) fn supports(self, function: WebFunction) -> bool {
        match function {
            WebFunction::Search => self != Self::Native,
            WebFunction::Fetch => true,
        }
    }
}
