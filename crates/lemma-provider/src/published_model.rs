use lemma_core::{
    ApiFormat, CAPABILITY_CATALOG, CapabilityKey, PARAM_CATALOG, ParamCatalogEntry, ParamDomain,
    ParamKey, ParamSpec, TemplateDomain,
};

use crate::model_registry::{RegistryBudget, RegistryModel};
use crate::provider_model::ProviderModel;
use crate::release_date;

/// Default output limit of a model whose published limit would leave no room for the prompt, or
/// whose context window is unknown.
const DEFAULT_OUTPUT_TOKENS: i64 = 32_768;

/// Builds a model from the metadata models.dev publishes for it and the defaults of
/// `api_format`; reasoning controls are mounted without a default, so the provider's own
/// default applies until a user picks a value.
///
/// `vendor_models` are the preset models of the vendor behind the same endpoint, empty for
/// any other endpoint. The developer role, encrypted reasoning, and built-in web search that
/// all of them mount belong to the vendor's API, so the model mounts them too.
pub(crate) fn build(
    id: &str,
    api_format: ApiFormat,
    published: &RegistryModel,
    vendor_models: &[ProviderModel],
) -> ProviderModel {
    let defaults = ProviderModel::new(id, api_format, published.context_window);
    let params = PARAM_CATALOG
        .iter()
        .filter(|entry| entry.api_format == api_format)
        .filter_map(|entry| {
            let domain = published_domain(entry, published)
                .or_else(|| mounted(&defaults, entry.key).cloned())
                .or_else(|| vendor_web_search(vendor_models, entry.key))?;
            Some(ParamSpec {
                key: entry.key.as_str().to_owned(),
                domain,
            })
        })
        .collect();
    ProviderModel {
        release_date: release_date::normalize(
            published.release_date.as_deref().unwrap_or_default(),
        ),
        capabilities: capabilities(&defaults.capabilities, api_format, published, vendor_models),
        params,
        ..defaults
    }
}

/// The capabilities `api_format` offers that the model mounts, in catalog order.
fn capabilities(
    defaults: &[CapabilityKey],
    api_format: ApiFormat,
    published: &RegistryModel,
    vendor_models: &[ProviderModel],
) -> Vec<CapabilityKey> {
    let vendor_wide = |key: CapabilityKey| {
        !vendor_models.is_empty()
            && vendor_models
                .iter()
                .all(|model| model.capabilities.contains(&key))
    };
    let mounts = |key: CapabilityKey| match key {
        CapabilityKey::Tools => published
            .tool_call
            .unwrap_or_else(|| defaults.contains(&key)),
        CapabilityKey::ImageInput => published.image_input,
        CapabilityKey::AudioInput => published.audio_input,
        CapabilityKey::VideoInput => published.video_input,
        CapabilityKey::FileInput => published.file_input,
        CapabilityKey::AlwaysReplayReasoning => {
            published.reasoning_field.as_deref() == Some("reasoning_content")
        }
        CapabilityKey::EncryptedReasoning => published.reasoning.is_some() && vendor_wide(key),
        CapabilityKey::DeveloperRole
        | CapabilityKey::DeepseekWebSearch
        | CapabilityKey::GlmWebSearch
        | CapabilityKey::GoogleSearch
        | CapabilityKey::UrlContext => vendor_wide(key),
        CapabilityKey::StreamIncludeUsage
        | CapabilityKey::PromptCacheKey
        | CapabilityKey::ThinkingBlockBinding
        | CapabilityKey::InlineInstructions => defaults.contains(&key),
    };
    CAPABILITY_CATALOG
        .iter()
        .filter(|entry| entry.api_format == api_format)
        .map(|entry| entry.key)
        .filter(|&key| mounts(key))
        .collect()
}

/// The domain models.dev metadata gives the parameter of `entry`, if any.
fn published_domain(entry: &ParamCatalogEntry, published: &RegistryModel) -> Option<ParamDomain> {
    let is_anthropic = entry.api_format == ApiFormat::AnthropicMessages;
    match entry.key {
        ParamKey::MaxTokens if is_anthropic => {
            let limit = published
                .max_output_tokens
                .map(i64::from)
                .filter(|&limit| limit >= 1)?;
            let leaves_room = published
                .context_window
                .is_some_and(|context| limit < i64::from(context));
            let default_value = if leaves_room {
                limit
            } else {
                limit.min(DEFAULT_OUTPUT_TOKENS)
            };
            Some(ParamDomain::IntRange {
                min: Some(1),
                max: Some(limit),
                default_value: Some(default_value),
            })
        }
        ParamKey::ReasoningEffort | ParamKey::Effort | ParamKey::ThinkingLevel => {
            let efforts = &published.reasoning.as_ref()?.efforts;
            choices(entry.template, |value| {
                efforts
                    .iter()
                    .any(|effort| effort.eq_ignore_ascii_case(value))
            })
        }
        ParamKey::Thinking => {
            let reasoning = published.reasoning.as_ref()?;
            let enabling = match (is_anthropic, reasoning.budget) {
                (true, None) => "adaptive",
                (true, Some(_)) | (false, _) => "enabled",
            };
            if !is_anthropic && !reasoning.toggle {
                return None;
            }
            choices(entry.template, |value| {
                value == enabling || (reasoning.toggle && value == "disabled")
            })
        }
        ParamKey::ThinkingBudgetTokens => {
            let budget = published_budget(published)?;
            Some(ParamDomain::IntRange {
                min: budget.min,
                max: budget.max,
                default_value: budget.min,
            })
        }
        ParamKey::ThinkingBudget => {
            let budget = published_budget(published)?;
            Some(ParamDomain::IntRange {
                min: budget.min,
                max: budget.max,
                default_value: None,
            })
        }
        ParamKey::IncludeThoughts => published.reasoning.as_ref().map(|_| ParamDomain::Bool {
            default_value: Some(true),
        }),
        _ => None,
    }
}

/// The reasoning token budget models.dev publishes; `None` when its bounds are inverted.
fn published_budget(published: &RegistryModel) -> Option<RegistryBudget> {
    let budget = published.reasoning.as_ref()?.budget?;
    if let (Some(lo), Some(hi)) = (budget.min, budget.max)
        && lo > hi
    {
        return None;
    }
    Some(budget)
}

/// The choices of `template` that `accepts` keeps; `None` when it keeps none.
fn choices(template: TemplateDomain, accepts: impl Fn(&str) -> bool) -> Option<ParamDomain> {
    let TemplateDomain::Enum { values, .. } = template else {
        return None;
    };
    let values: Vec<String> = values
        .iter()
        .filter(|value| accepts(value))
        .map(|value| (*value).to_owned())
        .collect();
    (!values.is_empty()).then_some(ParamDomain::Enum {
        values,
        default_value: None,
    })
}

fn vendor_web_search(vendor_models: &[ProviderModel], key: ParamKey) -> Option<ParamDomain> {
    if !matches!(
        key,
        ParamKey::WebSearchContextSize | ParamKey::WebSearchMaxUses
    ) {
        return None;
    }
    let (first, others) = vendor_models.split_first()?;
    let domain = mounted(first, key)?;
    others
        .iter()
        .all(|model| mounted(model, key).is_some())
        .then(|| domain.clone())
}

fn mounted(model: &ProviderModel, key: ParamKey) -> Option<&ParamDomain> {
    model
        .params
        .iter()
        .find(|spec| spec.key == key.as_str())
        .map(|spec| &spec.domain)
}
