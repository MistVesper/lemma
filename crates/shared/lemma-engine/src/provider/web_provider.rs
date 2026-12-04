use uuid::Uuid;

/// Built-in web backends, in their listing order. Native fetches without a key and cannot search.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, sqlx::Type)]
#[sqlx(rename_all = "lowercase")]
pub enum WebProviderKind {
    Native,
    Exa,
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
        function == WebFunction::Fetch || self != Self::Native
    }
}

/// The web operation a fallback order applies to.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum WebFunction {
    Search,
    Fetch,
}

/// A web provider with its plaintext API key, always empty for native.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct WebProviderView {
    pub id: Uuid,
    pub kind: WebProviderKind,
    pub name: String,
    pub enabled: bool,
    pub api_key: String,
    pub search_rank: i32,
    pub fetch_rank: i32,
}

/// `None` keeps a field; an empty key clears the key and disables the provider.
#[derive(Debug, Default)]
pub struct UpdateWebInput {
    pub api_key: Option<String>,
    pub enabled: Option<bool>,
}

/// An enabled backend with its plaintext key; native has neither base URL nor key.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct WebBackend {
    pub kind: WebProviderKind,
    pub base_url: String,
    pub api_key: String,
}
