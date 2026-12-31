use lemma_core::{CapabilityKey, Message, ToolSpec};

use crate::param_resolve::ResolvedWireParams;

/// One streaming or single-JSON model call sent by a turn step to its adapter.
#[derive(Debug, Clone, Default)]
pub struct ModelRequest {
    /// Model identifier expected by the upstream vendor.
    pub model: String,
    /// Active session identifier, sent when `capabilities` holds
    /// [`CapabilityKey::PromptCacheKey`].
    pub session_id: Option<String>,
    /// Zero-based step index within the active user turn.
    pub step: u32,
    /// System instructions sent ahead of history; `None` sends none.
    pub system_prompt: Option<String>,
    /// Canonical root-to-leaf message history filtered for this model.
    pub messages: Vec<Message>,
    /// Tool definitions advertised to the model; empty disables function tool calls.
    pub tools: Vec<ToolSpec>,
    /// Static capabilities mounted on the target model.
    pub capabilities: Vec<CapabilityKey>,
    /// Validated and derived wire parameters for this step.
    pub wire: ResolvedWireParams,
}
