use std::collections::HashSet;

use crate::endpoint::ApiFormat;
use crate::model_param::{
    ModelCapabilities, ParamDomain, ParamSpec, ParamValidationError, ParamViolation,
};
use crate::param_catalog_data::{PARAM_CATALOG, ParamCatalogEntry, TemplateDomain};
use crate::param_key::ParamKey;

const MAX_STRING_LIST_ITEMS: u32 = 64;

/// Looks up the catalog definition for `(api_format, key)`.
#[must_use]
pub fn find_catalog_entry(
    api_format: ApiFormat,
    key: ParamKey,
) -> Option<&'static ParamCatalogEntry> {
    PARAM_CATALOG
        .iter()
        .find(|entry| entry.api_format == api_format && entry.key == key)
}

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

/// Basic capabilities and parameter specs used for a model ID not listed on a provider.
#[must_use]
pub fn unlisted_model_defaults(
    api_format: ApiFormat,
    tools: bool,
) -> (ModelCapabilities, Vec<ParamSpec>) {
    let mut capabilities = ModelCapabilities {
        tools,
        ..Default::default()
    };
    let stream_on = ParamSpec {
        key: ParamKey::Stream.as_str().to_owned(),
        domain: ParamDomain::Bool {
            default_value: Some(true),
        },
    };
    let store_off = ParamSpec {
        key: ParamKey::Store.as_str().to_owned(),
        domain: ParamDomain::Bool {
            default_value: Some(false),
        },
    };
    let params = match api_format {
        ApiFormat::OpenAiCompatible => {
            capabilities.stream_include_usage = true;
            vec![stream_on]
        }
        ApiFormat::OpenAiResponses | ApiFormat::Gemini => vec![stream_on, store_off],
        ApiFormat::Anthropic => vec![
            stream_on,
            ParamSpec {
                key: ParamKey::MaxTokens.as_str().to_owned(),
                domain: ParamDomain::IntRange {
                    min: Some(1),
                    max: Some(32_768),
                    default_value: Some(32_768),
                },
            },
        ],
    };
    (capabilities, params)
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
            TemplateDomain::IntRange { hard_min, .. },
        ) => {
            let effective_min = match (min, hard_min) {
                (Some(lo), Some(floor)) if lo < floor => {
                    return Err(out_of_range("min is below hard lower bound"));
                }
                (Some(lo), _) => Some(lo),
                (None, floor) => floor,
            };
            if let (Some(lo), Some(hi)) = (effective_min, max)
                && lo > hi
            {
                return Err(out_of_range("min exceeds max"));
            }
            if let Some(def) = default_value
                && (effective_min.is_some_and(|lo| def < lo) || max.is_some_and(|hi| def > hi))
            {
                return Err(out_of_range("default_value outside int_range bounds"));
            }
            Ok(ParamDomain::IntRange {
                min: effective_min,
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
            if max_items == 0 || max_items > MAX_STRING_LIST_ITEMS {
                return Err(out_of_range("string_list max_items must be in 1..=64"));
            }
            Ok(ParamDomain::StringList { max_items })
        }
        _ => Err(unsupported(
            "parameter domain variant does not match catalog schema",
        )),
    }
}
