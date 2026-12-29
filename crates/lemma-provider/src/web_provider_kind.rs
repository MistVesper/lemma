use serde::{Deserialize, Serialize};

use crate::provider_service::WebFunction;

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
    pub(crate) const ALL: [Self; 3] = [Self::Native, Self::Exa, Self::DeepSeek];

    /// The backend whose web provider id is `id`, or `None` when there is none.
    #[must_use]
    pub fn parse(id: &str) -> Option<Self> {
        Self::ALL.into_iter().find(|kind| kind.as_str() == id)
    }

    /// The web provider id, by which `providers.json` and `auth.db` identify the backend.
    pub(crate) const fn as_str(self) -> &'static str {
        match self {
            Self::Native => "native",
            Self::Exa => "exa",
            Self::DeepSeek => "deepseek",
        }
    }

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
