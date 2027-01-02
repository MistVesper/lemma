use lemma_core::KnownVendor::{self, Anthropic, Deepseek, Gemini, Glm, Kimi, Openai, Qwen};
use serde::{Deserialize, Serialize};

/// Values of the vendor field of a model that name a known vendor.
const ALIASES: &[(&str, KnownVendor)] = &[
    ("openai", Openai),
    ("anthropic", Anthropic),
    ("gemini", Gemini),
    ("google", Gemini),
    ("deepseek", Deepseek),
    ("glm", Glm),
    ("zhipu", Glm),
    ("kimi", Kimi),
    ("moonshot", Kimi),
    ("qwen", Qwen),
];

/// Domains on which a vendor serves only its own models.
const OFFICIAL_DOMAINS: &[(&str, KnownVendor)] = &[
    ("api.openai.com", Openai),
    ("api.anthropic.com", Anthropic),
    ("generativelanguage.googleapis.com", Gemini),
    ("api.deepseek.com", Deepseek),
    ("bigmodel.cn", Glm),
    ("z.ai", Glm),
    ("api.moonshot.cn", Kimi),
    ("api.moonshot.ai", Kimi),
    ("dashscope.aliyuncs.com", Qwen),
    ("dashscope-intl.aliyuncs.com", Qwen),
    ("dashscope-us.aliyuncs.com", Qwen),
];

/// Organizations that publish models as `<organization>/<model>`.
const ORGANIZATIONS: &[(&str, KnownVendor)] = &[
    ("openai", Openai),
    ("anthropic", Anthropic),
    ("google", Gemini),
    ("deepseek", Deepseek),
    ("deepseek-ai", Deepseek),
    ("z-ai", Glm),
    ("zai-org", Glm),
    ("thudm", Glm),
    ("zhipuai", Glm),
    ("moonshotai", Kimi),
    ("qwen", Qwen),
    ("alibaba", Qwen),
];

/// Model families that the name of a model starts with.
const FAMILIES: &[(&str, KnownVendor)] = &[
    ("gpt", Openai),
    ("chatgpt", Openai),
    ("o1", Openai),
    ("o3", Openai),
    ("o4", Openai),
    ("claude", Anthropic),
    ("gemini", Gemini),
    ("deepseek", Deepseek),
    ("glm", Glm),
    ("chatglm", Glm),
    ("kimi", Kimi),
    ("moonshot", Kimi),
    ("qwen", Qwen),
    ("qwq", Qwen),
];

/// Words that name a vendor anywhere in the ID or name of a provider.
const PROVIDER_WORDS: &[(&str, KnownVendor)] = &[
    ("claude", Anthropic),
    ("anthropic", Anthropic),
    ("gemini", Gemini),
    ("google", Gemini),
    ("deepseek", Deepseek),
    ("glm", Glm),
    ("zhipu", Glm),
    ("z-ai", Glm),
    ("z.ai", Glm),
    ("kimi", Kimi),
    ("moonshot", Kimi),
    ("qwen", Qwen),
    ("gpt", Openai),
    ("openai", Openai),
];

/// The vendor of a model as clients draw and label it.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(tag = "case", content = "value", rename_all = "camelCase")]
#[cfg_attr(feature = "ts", derive(ts_rs::TS))]
#[cfg_attr(feature = "uniffi", derive(uniffi::Enum))]
pub enum ResolvedVendor {
    /// A vendor with a brand mark and its own catalog extensions.
    Known(KnownVendor),
    /// The declared name of any other vendor.
    Custom(String),
}

/// The vendor of model `model_id`: the declared `vendor`, else the one whose official API
/// `base_url` addresses, else the organization before the first `/` of the ID, else the model
/// family its last path segment starts with.
#[must_use]
pub fn resolve_model_vendor(
    vendor: &str,
    model_id: &str,
    base_url: &str,
) -> Option<ResolvedVendor> {
    let declared = vendor.trim();
    if !declared.is_empty() {
        let known = find(ALIASES, |alias| declared.eq_ignore_ascii_case(alias));
        return Some(known.map_or_else(
            || ResolvedVendor::Custom(declared.to_owned()),
            ResolvedVendor::Known,
        ));
    }
    let id = model_id.trim().to_ascii_lowercase();
    official_vendor(base_url)
        .or_else(|| organization_vendor(&id))
        .or_else(|| family_vendor(&id))
        .map(ResolvedVendor::Known)
}

/// The vendor that `provider_id` names, else the one `name` names.
#[must_use]
pub fn resolve_provider_vendor(provider_id: &str, name: &str) -> Option<KnownVendor> {
    [provider_id, name].into_iter().find_map(|text| {
        let text = text.to_ascii_lowercase();
        find(PROVIDER_WORDS, |word| text.contains(word))
    })
}

fn official_vendor(base_url: &str) -> Option<KnownVendor> {
    let host = host_of(base_url);
    find(OFFICIAL_DOMAINS, |domain| {
        host.strip_suffix(domain)
            .is_some_and(|subdomain| subdomain.is_empty() || subdomain.ends_with('.'))
    })
}

fn organization_vendor(id: &str) -> Option<KnownVendor> {
    let (organization, _) = id.split_once('/')?;
    find(ORGANIZATIONS, |known| organization == known)
}

fn family_vendor(id: &str) -> Option<KnownVendor> {
    let name = id.rsplit_once('/').map_or(id, |(_, name)| name);
    find(FAMILIES, |family| {
        name.strip_prefix(family).is_some_and(|rest| {
            rest.is_empty()
                || rest.starts_with(|next: char| {
                    matches!(next, '-' | '.' | '_') || next.is_ascii_digit()
                })
        })
    })
}

/// The lowercase host of `base_url` without user info and port.
fn host_of(base_url: &str) -> String {
    let url = base_url.trim();
    let rest = url.split_once("://").map_or(url, |(_, rest)| rest);
    let authority = rest.split(['/', '?', '#']).next().unwrap_or_default();
    let host = authority
        .rsplit_once('@')
        .map_or(authority, |(_, host)| host);
    host.split(':')
        .next()
        .unwrap_or_default()
        .to_ascii_lowercase()
}

fn find(table: &[(&str, KnownVendor)], matches: impl Fn(&str) -> bool) -> Option<KnownVendor> {
    table
        .iter()
        .find(|(text, _)| matches(text))
        .map(|&(_, vendor)| vendor)
}
