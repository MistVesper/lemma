use lemma_core::{ApiFormat, ResolvedTurnPlan};

/// A provider adapter bound for one turn, with resolved capabilities and step parameters.
#[derive(Debug)]
pub struct ProviderBinding<A> {
    /// Adapter connected to the selected endpoint.
    pub adapter: A,
    /// API format the turn uses and records on assistant messages.
    pub api_format: ApiFormat,
    /// Context window in tokens of the selected model.
    pub context_window: u32,
    /// Validated turn execution plan and per-step wire parameter factory.
    pub plan: ResolvedTurnPlan,
}
