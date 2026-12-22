use lemma_core::{Field, FieldRule, wire};
use lemma_store::provider::{ProviderError, ProviderModel};

/// `rows` in stored form, and the rows whose context window the stored form cannot hold.
/// Those get a window of 0, which makes the store reject the input together with its other
/// violations; [`mark_out_of_range`] then names the rule they broke.
pub(super) fn into_stored(rows: Vec<wire::Model>) -> (Vec<ProviderModel>, Vec<i32>) {
    let mut models = Vec::with_capacity(rows.len());
    let mut out_of_range = Vec::new();
    for (row, model_index) in rows.into_iter().zip(0..) {
        let context_window = u32::try_from(row.context_window).unwrap_or_else(|_| {
            out_of_range.push(model_index);
            0
        });
        models.push(ProviderModel {
            id: row.id,
            name: row.name,
            enabled: row.enabled,
            context_window,
            vendor: row.vendor,
            release_date: row.release_date,
            capabilities: row.capabilities,
            params: row.params,
        });
    }
    (models, out_of_range)
}

/// `error` with the context windows of the `out_of_range` rows reported as such instead of
/// as missing.
pub(super) fn mark_out_of_range(error: ProviderError, out_of_range: &[i32]) -> ProviderError {
    let ProviderError::Invalid(mut violations) = error else {
        return error;
    };
    for violation in &mut violations {
        if let Field::ModelContextWindow { model_index } = &violation.field
            && out_of_range.contains(model_index)
        {
            violation.rule = FieldRule::OutOfRange;
        }
    }
    ProviderError::Invalid(violations)
}
