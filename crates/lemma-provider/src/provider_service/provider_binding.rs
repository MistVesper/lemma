use lemma_ai::{ModelAdapter, ResolvedTurnPlan};
use lemma_core::ApiFormat;

/// A provider adapter bound for one turn, with resolved capabilities and wire parameters.
#[derive(Debug)]
pub struct ProviderBinding {
    /// Adapter connected to the selected endpoint.
    pub adapter: ModelAdapter,
    /// API format the turn uses and records on assistant messages.
    pub api_format: ApiFormat,
    /// Context window in tokens of the selected model; `None` when unknown.
    pub context_window: Option<u32>,
    /// Validated turn execution plan and wire parameters.
    pub plan: ResolvedTurnPlan,
}
