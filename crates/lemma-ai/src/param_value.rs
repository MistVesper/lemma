use lemma_core::ParamValue;

pub(crate) fn as_bool(value: &ParamValue) -> Option<bool> {
    match value {
        ParamValue::Bool(value) => Some(*value),
        _ => None,
    }
}

pub(crate) fn as_int(value: &ParamValue) -> Option<i64> {
    match value {
        ParamValue::Int(value) => Some(*value),
        _ => None,
    }
}

pub(crate) fn as_pos_int(value: &ParamValue) -> Option<i64> {
    as_int(value).filter(|&value| value >= 1)
}

pub(crate) fn as_float(value: &ParamValue) -> Option<f64> {
    match value {
        ParamValue::Float(value) if value.is_finite() => Some(*value),
        _ => None,
    }
}

pub(crate) fn as_str(value: &ParamValue) -> Option<String> {
    match value {
        ParamValue::Str(value) => Some(value.clone()),
        _ => None,
    }
}

pub(crate) fn as_strings(value: &ParamValue) -> Vec<String> {
    match value {
        ParamValue::Strings(items) => items.clone(),
        _ => Vec::new(),
    }
}

pub(crate) fn clamp_i64(val: i64, min: Option<i64>, max: Option<i64>) -> Option<i64> {
    let after_min = min.map_or(val, |lo| val.max(lo));
    Some(match (min, max) {
        (Some(lo), Some(hi)) if lo > hi => after_min,
        (_, Some(hi)) => after_min.min(hi),
        (_, None) => after_min,
    })
}

pub(crate) fn clamp_f64(val: f64, min: f64, max: f64) -> Option<f64> {
    val.is_finite().then(|| {
        if min.is_finite() && max.is_finite() && min <= max {
            val.clamp(min, max)
        } else {
            val
        }
    })
}
