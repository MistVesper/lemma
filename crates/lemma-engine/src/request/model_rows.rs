use lemma_core::wire;
use lemma_store::provider::ProviderModel;

/// `rows` in stored form. A context window the stored form cannot hold becomes 0, which the
/// store rejects as out of range together with the other violations of the input.
pub(super) fn into_stored(rows: Vec<wire::Model>) -> Vec<ProviderModel> {
    rows.into_iter()
        .map(|row| ProviderModel {
            id: row.id,
            name: row.name,
            enabled: row.enabled,
            context_window: row
                .context_window
                .map(|window| u32::try_from(window).unwrap_or_default()),
            vendor: row.vendor,
            release_date: row.release_date,
            capabilities: row.capabilities,
            params: row.params,
        })
        .collect()
}
