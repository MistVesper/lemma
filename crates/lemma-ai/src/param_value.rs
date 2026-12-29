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
    if let (Some(lo), Some(hi)) = (min, max)
        && lo > hi
    {
        return None;
    }
    let raised = min.map_or(val, |lo| val.max(lo));
    Some(max.map_or(raised, |hi| raised.min(hi)))
}

pub(crate) fn clamp_f64(val: f64, min: f64, max: f64) -> Option<f64> {
    let is_usable = val.is_finite() && min.is_finite() && max.is_finite() && min <= max;
    is_usable.then(|| val.clamp(min, max))
}
