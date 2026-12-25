use std::collections::HashMap;

use crate::api_format::ApiFormat;
use crate::model_param::{ParamDomain, ParamSpec, ParamSurface, TurnParams, WebSearchMode};
use crate::param_catalog_data::PARAM_CATALOG;
use crate::param_control::{ParamControl, ParamControlMeta, ParamControlVariant};
use crate::param_key::ParamKey;
use crate::param_state::ParamState;

/// Resolves the request parameters `specs` mounts on a model, fitting the `stored` session
/// states to the declared domains and falling back to the model's defaults.
///
/// Unknown keys and choices without values are skipped.
#[must_use]
pub fn param_controls(
    api_format: ApiFormat,
    specs: &[ParamSpec],
    stored: &HashMap<String, ParamState>,
) -> Vec<ParamControl> {
    specs
        .iter()
        .filter_map(|spec| param_control(api_format, spec, stored.get(&spec.key)))
        .collect()
}

/// Encodes the switched-on `controls` as the parameters of a turn; parameters of the web
/// surface are sent only when `web_search_mode` is [`WebSearchMode::Builtin`].
#[must_use]
pub fn turn_params(controls: &[ParamControl], web_search_mode: WebSearchMode) -> TurnParams {
    let sends_web = web_search_mode == WebSearchMode::Builtin;
    let sent = controls
        .iter()
        .filter(|control| control.state().is_on())
        .filter(|control| sends_web || control.meta.surface != ParamSurface::Web)
        .map(|control| (control.name.clone(), control.state().to_param_value()))
        .collect();
    TurnParams::Explicit(sent)
}

fn param_control(
    api_format: ApiFormat,
    spec: &ParamSpec,
    stored: Option<&ParamState>,
) -> Option<ParamControl> {
    let key = ParamKey::parse(&spec.key)?;
    let entry = PARAM_CATALOG
        .iter()
        .find(|entry| entry.api_format == api_format && entry.key == key);
    let variant = control_variant(&spec.domain, entry.and_then(|entry| entry.step), stored)?;
    Some(ParamControl {
        name: spec.key.clone(),
        meta: ParamControlMeta {
            surface: entry.map_or(ParamSurface::Params, |entry| entry.surface),
            wire: entry.map_or(key.as_str(), |entry| entry.wire).to_owned(),
            group: entry.map_or("", |entry| entry.group).to_owned(),
        },
        variant,
    })
}

fn control_variant(
    domain: &ParamDomain,
    step: Option<f64>,
    stored: Option<&ParamState>,
) -> Option<ParamControlVariant> {
    let is_on = |by_default: bool| stored.map_or(by_default, ParamState::is_on);
    Some(match domain {
        ParamDomain::Bool { default_value } => {
            let value = match stored {
                Some(ParamState::Bool { value, .. }) => *value,
                _ => default_value.unwrap_or(true),
            };
            let on = is_on(default_value.is_some());
            ParamControlVariant::Bool {
                default_value: *default_value,
                state: ParamState::Bool { on, value },
            }
        }
        ParamDomain::Enum {
            values,
            default_value,
        } => {
            let first = values.first()?;
            let chosen = match stored {
                Some(ParamState::Choice { value, .. }) => Some(value),
                _ => None,
            };
            let value = [chosen, default_value.as_ref()]
                .into_iter()
                .flatten()
                .find(|value| values.contains(value))
                .unwrap_or(first)
                .clone();
            let on = is_on(default_value.is_some());
            ParamControlVariant::Choice {
                values: values.clone(),
                default_value: default_value.clone(),
                state: ParamState::Choice { on, value },
            }
        }
        ParamDomain::IntRange {
            min,
            max,
            default_value,
        } => {
            let value = match stored {
                Some(ParamState::Int { value, .. }) => Some(*value),
                _ => *default_value,
            };
            let value = fit_int(value, *min, *max);
            let on = is_on(default_value.is_some());
            ParamControlVariant::Int {
                min: *min,
                max: *max,
                step: step.unwrap_or(1.0),
                default_value: *default_value,
                state: ParamState::Int { on, value },
            }
        }
        ParamDomain::FloatRange {
            min,
            max,
            default_value,
        } => {
            let value = match stored {
                Some(ParamState::Float { value, .. }) => *value,
                _ => default_value.unwrap_or(*min),
            };
            let value = value.max(*min).min(*max);
            let on = is_on(default_value.is_some());
            ParamControlVariant::Float {
                min: *min,
                max: *max,
                step: step.unwrap_or(0.1),
                default_value: *default_value,
                state: ParamState::Float { on, value },
            }
        }
        ParamDomain::StringList { max_items } => {
            let items: &[String] = match stored {
                Some(ParamState::List { value, .. }) => value,
                _ => &[],
            };
            let limit = usize::try_from(*max_items).unwrap_or(0).min(items.len());
            let value = items[..limit].to_vec();
            let on = is_on(false);
            ParamControlVariant::List {
                max_items: *max_items,
                state: ParamState::List { on, value },
            }
        }
    })
}

/// Fits `value` to the bounds; a missing one starts at `min` or 0, raised to 1 when `max` is
/// declared.
fn fit_int(value: Option<i64>, min: Option<i64>, max: Option<i64>) -> i64 {
    let lowest = min.unwrap_or(0);
    let value = value.unwrap_or(if max.is_some() { lowest.max(1) } else { lowest });
    value
        .max(min.unwrap_or(i64::MIN))
        .min(max.unwrap_or(i64::MAX))
}
