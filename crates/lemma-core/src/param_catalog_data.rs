mod anthropic_messages;
mod capabilities;
mod google_generative_ai;
mod openai_chat_completions;
mod openai_responses;

use crate::api_format::ApiFormat;
use crate::model_param::{ParamDomain, ParamSpec, ParamSurface};
use crate::param_key::ParamKey;

/// Compile-time template domain for a catalog entry.
#[derive(Debug, Clone, Copy)]
pub enum TemplateDomain {
    /// Boolean flag template with optional default.
    Bool(Option<bool>),
    /// Integer range template `(min, max, default)`.
    IntRange {
        /// Default template lower bound.
        min: Option<i64>,
        /// Default template upper bound.
        max: Option<i64>,
        /// Default template initial value.
        default_value: Option<i64>,
    },
    /// Floating-point range template `(min, max, default)`.
    FloatRange {
        /// Default template lower bound.
        min: f64,
        /// Default template upper bound.
        max: f64,
        /// Default template initial value.
        default_value: Option<f64>,
    },
    /// Enum choice template listing every legal wire choice in canonical order.
    Enum {
        /// Complete ordered set of allowed wire strings.
        values: &'static [&'static str],
        /// Default template selection.
        default_value: Option<&'static str>,
    },
    /// String list template with default `max_items`.
    StringList(i32),
}

impl TemplateDomain {
    /// Converts the compile-time template into an owned [`ParamSpec`].
    #[must_use]
    pub fn to_param_spec(self, key: ParamKey) -> ParamSpec {
        let domain = match self {
            Self::Bool(default_value) => ParamDomain::Bool { default_value },
            Self::IntRange {
                min,
                max,
                default_value,
            } => ParamDomain::IntRange {
                min,
                max,
                default_value,
            },
            Self::FloatRange {
                min,
                max,
                default_value,
            } => ParamDomain::FloatRange {
                min,
                max,
                default_value,
            },
            Self::Enum {
                values,
                default_value,
            } => ParamDomain::Enum {
                values: values.iter().map(|s| (*s).to_owned()).collect(),
                default_value: default_value.map(str::to_owned),
            },
            Self::StringList(max_items) => ParamDomain::StringList { max_items },
        };
        ParamSpec {
            key: key.as_str().to_owned(),
            domain,
        }
    }
}

/// Static capability catalog metadata for one `(ApiFormat, ModelCapabilities field)`.
#[derive(Debug, Clone, Copy)]
pub struct CapabilityCatalogEntry {
    /// Owning API format.
    pub api_format: ApiFormat,
    /// Capability `snake_case` field name on [`crate::ModelCapabilities`].
    pub key: &'static str,
    /// Client UI surface (`Capability` or `Web`).
    pub surface: ParamSurface,
    /// Wire field path displayed in tooltips.
    pub wire: &'static str,
    /// Vendor filter tags, if vendor-specific.
    pub vendors: &'static [&'static str],
}

/// Static parameter catalog metadata for one `(ApiFormat, ParamKey)`.
#[derive(Debug, Clone, Copy)]
pub struct ParamCatalogEntry {
    /// Owning API format.
    pub api_format: ApiFormat,
    /// Strongly typed parameter key.
    pub key: ParamKey,
    /// Template domain and validation bounds.
    pub template: TemplateDomain,
    /// Client UI surface (`Pill`, `Params`, or `Web`).
    pub surface: ParamSurface,
    /// Wire field path displayed in tooltips.
    pub wire: &'static str,
    /// Composite UI grouping identifier (`""` when standalone).
    pub group: &'static str,
    /// Optional UI step hint for numeric controls.
    pub step: Option<f64>,
    /// Vendor filter tags, if vendor-specific.
    pub vendors: &'static [&'static str],
}

#[derive(Clone, Copy)]
pub(super) struct UiSpec {
    surface: ParamSurface,
    wire: &'static str,
    group: &'static str,
    step: Option<f64>,
}

pub(super) const fn ui(surface: ParamSurface, wire: &'static str) -> UiSpec {
    UiSpec {
        surface,
        wire,
        group: "",
        step: None,
    }
}

pub(super) const fn ui_grp(
    surface: ParamSurface,
    wire: &'static str,
    group: &'static str,
) -> UiSpec {
    UiSpec {
        surface,
        wire,
        group,
        step: None,
    }
}

pub(super) const fn ui_step(surface: ParamSurface, wire: &'static str, step: f64) -> UiSpec {
    UiSpec {
        surface,
        wire,
        group: "",
        step: Some(step),
    }
}

pub(super) const fn flag(default_value: Option<bool>) -> TemplateDomain {
    TemplateDomain::Bool(default_value)
}

pub(super) const fn int(
    min: Option<i64>,
    max: Option<i64>,
    default_value: Option<i64>,
) -> TemplateDomain {
    TemplateDomain::IntRange {
        min,
        max,
        default_value,
    }
}

pub(super) const fn float(min: f64, max: f64, default_value: Option<f64>) -> TemplateDomain {
    TemplateDomain::FloatRange {
        min,
        max,
        default_value,
    }
}

pub(super) const fn choice(
    values: &'static [&'static str],
    default_value: Option<&'static str>,
) -> TemplateDomain {
    TemplateDomain::Enum {
        values,
        default_value,
    }
}

pub(super) const fn list(max_items: i32) -> TemplateDomain {
    TemplateDomain::StringList(max_items)
}

pub(super) const fn entry(
    api_format: ApiFormat,
    key: ParamKey,
    template: TemplateDomain,
    ui_spec: UiSpec,
    vendors: &'static [&'static str],
) -> ParamCatalogEntry {
    ParamCatalogEntry {
        api_format,
        key,
        template,
        surface: ui_spec.surface,
        wire: ui_spec.wire,
        group: ui_spec.group,
        step: ui_spec.step,
        vendors,
    }
}

/// Canonical static capability catalog across all four API formats.
pub const CAPABILITY_CATALOG: &[CapabilityCatalogEntry] = capabilities::ENTRIES;

const TOTAL_PARAMS: usize = openai_chat_completions::ENTRIES.len()
    + openai_responses::ENTRIES.len()
    + anthropic_messages::ENTRIES.len()
    + google_generative_ai::ENTRIES.len();

const fn concat_catalogs() -> [ParamCatalogEntry; TOTAL_PARAMS] {
    let slices = [
        openai_chat_completions::ENTRIES,
        openai_responses::ENTRIES,
        anthropic_messages::ENTRIES,
        google_generative_ai::ENTRIES,
    ];
    let mut out = [openai_chat_completions::ENTRIES[0]; TOTAL_PARAMS];
    let (mut s_idx, mut dst) = (0, 0);
    while s_idx < slices.len() {
        let slice = slices[s_idx];
        let mut i = 0;
        while i < slice.len() {
            out[dst] = slice[i];
            dst += 1;
            i += 1;
        }
        s_idx += 1;
    }
    out
}

const PARAM_ARRAY: [ParamCatalogEntry; TOTAL_PARAMS] = concat_catalogs();

/// Canonical request parameter catalog across all four API formats.
pub const PARAM_CATALOG: &[ParamCatalogEntry] = &PARAM_ARRAY;

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn catalog_constructors_and_concat_match_static_table() {
        let plain = ui(ParamSurface::Params, "temp");
        let grouped = ui_grp(ParamSurface::Params, "cache.ttl", "cache");
        let stepped = ui_step(ParamSurface::Params, "temp", 0.1);
        let built = entry(
            ApiFormat::OpenAiChatCompletions,
            ParamKey::Temperature,
            float(0.0, 2.0, Some(1.0)),
            stepped,
            &["openai"],
        );
        assert_eq!(built.wire, "temp");
        assert_eq!(built.step, Some(0.1));
        assert_eq!(plain.group, "");
        assert_eq!(grouped.group, "cache");
        assert!(matches!(flag(Some(true)), TemplateDomain::Bool(Some(true))));
        assert!(matches!(
            int(Some(1), Some(4), Some(2)),
            TemplateDomain::IntRange {
                min: Some(1),
                max: Some(4),
                default_value: Some(2),
            }
        ));
        assert!(matches!(
            choice(&["a"], Some("a")),
            TemplateDomain::Enum {
                default_value: Some("a"),
                ..
            }
        ));
        assert!(matches!(list(4), TemplateDomain::StringList(4)));
        assert_eq!(concat_catalogs().len(), PARAM_CATALOG.len());
    }

    #[test]
    fn every_numeric_range_declares_a_positive_step() {
        for entry in PARAM_CATALOG {
            if let TemplateDomain::IntRange { .. } | TemplateDomain::FloatRange { .. } =
                entry.template
            {
                assert!(
                    entry.step.is_some_and(|s| s.is_finite() && s > 0.0),
                    "{entry:?}"
                );
            }
        }
    }
}
