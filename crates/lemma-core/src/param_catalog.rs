use std::collections::HashSet;

use crate::api_format::ApiFormat;
use crate::capability_key::CapabilityKey;
use crate::model_param::{ParamDomain, ParamSpec, ParamValidationError, ParamViolation};
use crate::param_catalog_data::{CAPABILITY_CATALOG, PARAM_CATALOG, TemplateDomain};
use crate::param_key::ParamKey;

/// Default output limit of an Anthropic Messages model whose own limit is unknown.
const DEFAULT_MAX_TOKENS: i64 = 32_768;

/// Validates and canonicalizes a model's declared [`ParamSpec`] list for `api_format`.
///
/// Entries are checked against [`PARAM_CATALOG`], enum value sets are normalized
/// into catalog declaration order, and the returned vector is sorted in catalog order.
///
/// # Errors
///
/// [`ParamValidationError`] when a key is unknown for `api_format`, duplicated,
/// paired with the wrong domain variant, or declares invalid bounds or defaults.
pub fn validate_and_normalize_params(
    api_format: ApiFormat,
    params: Vec<ParamSpec>,
) -> Result<Vec<ParamSpec>, ParamValidationError> {
    let mut seen = HashSet::with_capacity(params.len());
    let mut indexed: Vec<(usize, ParamSpec)> = Vec::with_capacity(params.len());

    for spec in params {
        let Some(key) = ParamKey::parse(&spec.key) else {
            return Err(ParamValidationError {
                key: spec.key,
                reason: "unknown parameter key",
                violation: ParamViolation::Unsupported,
            });
        };
        let Some((cat_idx, entry)) = PARAM_CATALOG
            .iter()
            .enumerate()
            .find(|(_, e)| e.api_format == api_format && e.key == key)
        else {
            return Err(ParamValidationError {
                key: spec.key,
                reason: "parameter is not supported by this API format",
                violation: ParamViolation::Unsupported,
            });
        };
        if !seen.insert(key) {
            return Err(ParamValidationError {
                key: spec.key,
                reason: "duplicate parameter key",
                violation: ParamViolation::Unsupported,
            });
        }
        let normalized_domain = validate_domain(&spec.key, spec.domain, entry.template)?;
        indexed.push((
            cat_idx,
            ParamSpec {
                key: key.as_str().to_owned(),
                domain: normalized_domain,
            },
        ));
    }

    indexed.sort_by_key(|(idx, _)| *idx);
    Ok(indexed.into_iter().map(|(_, spec)| spec).collect())
}

/// Validates a model's declared capabilities for `api_format` and sorts them in
/// [`CAPABILITY_CATALOG`] declaration order.
///
/// # Errors
///
/// [`ParamValidationError`] when `api_format` does not offer a capability or one is repeated.
pub fn validate_and_normalize_capabilities(
    api_format: ApiFormat,
    capabilities: Vec<CapabilityKey>,
) -> Result<Vec<CapabilityKey>, ParamValidationError> {
    let unsupported = |key: CapabilityKey, reason| ParamValidationError {
        key: key.as_str().to_owned(),
        reason,
        violation: ParamViolation::Unsupported,
    };
    let mut indexed: Vec<(usize, CapabilityKey)> = Vec::with_capacity(capabilities.len());
    for key in capabilities {
        let Some(position) = CAPABILITY_CATALOG
            .iter()
            .position(|entry| entry.api_format == api_format && entry.key == key)
        else {
            return Err(unsupported(
                key,
                "capability is not supported by this API format",
            ));
        };
        if indexed.contains(&(position, key)) {
            return Err(unsupported(key, "duplicate capability key"));
        }
        indexed.push((position, key));
    }
    indexed.sort_unstable();
    Ok(indexed.into_iter().map(|(_, key)| key).collect())
}

/// Capabilities and parameter specs, in catalog order, of a model known only by its API
/// format. The Anthropic format requires `max_tokens`, so it alone mounts an output limit.
/// Many servers implement Chat Completions without `store`, so it is sent there only once a
/// user sets it.
#[must_use]
pub fn new_model_defaults(api_format: ApiFormat) -> (Vec<CapabilityKey>, Vec<ParamSpec>) {
    let stream_on = ParamSpec {
        key: ParamKey::Stream.as_str().to_owned(),
        domain: ParamDomain::Bool {
            default_value: Some(true),
        },
    };
    let store = |default_value| ParamSpec {
        key: ParamKey::Store.as_str().to_owned(),
        domain: ParamDomain::Bool { default_value },
    };
    match api_format {
        ApiFormat::OpenAiChatCompletions => (
            vec![CapabilityKey::Tools, CapabilityKey::StreamIncludeUsage],
            vec![stream_on, store(None)],
        ),
        ApiFormat::OpenAiResponses => (
            vec![CapabilityKey::Tools, CapabilityKey::InlineInstructions],
            vec![stream_on, store(Some(false))],
        ),
        ApiFormat::GoogleGenerativeAi => (
            vec![CapabilityKey::Tools],
            vec![stream_on, store(Some(false))],
        ),
        ApiFormat::AnthropicMessages => (
            vec![CapabilityKey::Tools],
            vec![
                stream_on,
                ParamSpec {
                    key: ParamKey::MaxTokens.as_str().to_owned(),
                    domain: ParamDomain::IntRange {
                        min: Some(1),
                        max: None,
                        default_value: Some(DEFAULT_MAX_TOKENS),
                    },
                },
            ],
        ),
    }
}

fn validate_domain(
    key: &str,
    domain: ParamDomain,
    template: TemplateDomain,
) -> Result<ParamDomain, ParamValidationError> {
    let out_of_range = |reason: &'static str| ParamValidationError {
        key: key.to_owned(),
        reason,
        violation: ParamViolation::OutOfRange,
    };
    let unsupported = |reason: &'static str| ParamValidationError {
        key: key.to_owned(),
        reason,
        violation: ParamViolation::Unsupported,
    };
    match (domain, template) {
        (ParamDomain::Bool { default_value }, TemplateDomain::Bool(_)) => {
            Ok(ParamDomain::Bool { default_value })
        }
        (
            ParamDomain::IntRange {
                min,
                max,
                default_value,
            },
            TemplateDomain::IntRange { .. },
        ) => {
            if let (Some(lo), Some(hi)) = (min, max)
                && lo > hi
            {
                return Err(out_of_range("min exceeds max"));
            }
            if let Some(def) = default_value
                && (min.is_some_and(|lo| def < lo) || max.is_some_and(|hi| def > hi))
            {
                return Err(out_of_range("default_value outside int_range bounds"));
            }
            Ok(ParamDomain::IntRange {
                min,
                max,
                default_value,
            })
        }
        (
            ParamDomain::FloatRange {
                min,
                max,
                default_value,
            },
            TemplateDomain::FloatRange { .. },
        ) => {
            if !min.is_finite() || !max.is_finite() || min > max {
                return Err(out_of_range(
                    "float_range bounds must be finite with min <= max",
                ));
            }
            if let Some(def) = default_value
                && (!def.is_finite() || def < min || def > max)
            {
                return Err(out_of_range("default_value outside float_range bounds"));
            }
            Ok(ParamDomain::FloatRange {
                min,
                max,
                default_value,
            })
        }
        (
            ParamDomain::Enum {
                values,
                default_value,
            },
            TemplateDomain::Enum {
                values: catalog_values,
                ..
            },
        ) => {
            if values.is_empty() {
                return Err(unsupported("enum domain must allow at least one value"));
            }
            let mut seen = HashSet::with_capacity(values.len());
            for val in &values {
                if !catalog_values.contains(&val.as_str()) {
                    return Err(unsupported("enum domain contains unsupported choice"));
                }
                if !seen.insert(val.as_str()) {
                    return Err(unsupported("enum domain contains duplicate choice"));
                }
            }
            let ordered: Vec<String> = catalog_values
                .iter()
                .filter(|choice| seen.contains(*choice))
                .map(|choice| (*choice).to_owned())
                .collect();
            if let Some(def) = &default_value
                && !ordered.contains(def)
            {
                return Err(out_of_range(
                    "default_value is not among allowed enum choices",
                ));
            }
            Ok(ParamDomain::Enum {
                values: ordered,
                default_value,
            })
        }
        (ParamDomain::StringList { max_items }, TemplateDomain::StringList(_)) => {
            if max_items < 1 {
                return Err(out_of_range("string_list max_items must be at least 1"));
            }
            Ok(ParamDomain::StringList { max_items })
        }
        _ => Err(unsupported(
            "parameter domain variant does not match catalog schema",
        )),
    }
}
