#![deny(clippy::wildcard_enum_match_arm)]

use futures::StreamExt;
use lemma_core::{
    Adapter, Connector, ContentBlock, Failure, FailureReason, Message, ModelRequest, StreamEvent,
    TextContent, TurnParams, WebSearchMode,
};
use uuid::Uuid;

use crate::provider::provider_error::ProviderError;

use super::providers::ProviderService;

const CHECK_PROMPT: &str = "ping";

impl<C: Connector> ProviderService<C> {
    /// Sends a one-message generation request for `model` through a stored
    /// provider and succeeds once the model emits a text delta or finishes
    /// its reply.
    ///
    /// # Errors
    ///
    /// [`ProviderError::ModelRequired`] when `model` is blank,
    /// [`ProviderError::NotFound`] when no such provider exists,
    /// [`ProviderError::ModelNotFound`] when the provider does not list the model,
    /// [`ProviderError::KeyUnreadable`] when opening the key fails,
    /// [`ProviderError::Check`] carrying the adapter's failure when the upstream
    /// call fails or the stream breaks the adapter contract, and
    /// [`ProviderError::Store`] when the database fails.
    pub async fn check(&self, id: Uuid, model: &str) -> Result<(), ProviderError> {
        let model = model.trim();
        if model.is_empty() {
            return Err(ProviderError::ModelRequired);
        }
        let row = self.find_verified_row(id).await?;
        let Some(target) = row.models.iter().find(|entry| entry.id == model) else {
            return Err(ProviderError::ModelNotFound);
        };
        let plan = target.resolve_turn(
            row.api_format,
            WebSearchMode::Off,
            &TurnParams::ModelDefaults,
        );
        let endpoint = self.endpoint_from_row(&row)?;
        let request = ModelRequest {
            model: model.to_owned(),
            session_id: None,
            step: 0,
            system_prompt: None,
            messages: vec![Message::User {
                content: vec![ContentBlock::Text(TextContent {
                    text: CHECK_PROMPT.to_owned(),
                })],
            }],
            tools: Vec::new(),
            capabilities: plan.capabilities,
            wire: plan.step_params.for_step(0),
        };
        let mut events = self
            .connector
            .connect(endpoint)
            .stream(request)
            .await
            .map_err(|e| ProviderError::Check(e.failure))?;
        while let Some(event) = events.next().await {
            match event {
                Err(e) => return Err(ProviderError::Check(e.failure)),
                Ok(StreamEvent::TextDelta { .. } | StreamEvent::Done { .. }) => return Ok(()),
                Ok(
                    StreamEvent::TextStart
                    | StreamEvent::TextEnd
                    | StreamEvent::ThinkingStart
                    | StreamEvent::ThinkingDelta { .. }
                    | StreamEvent::ThinkingEnd { .. }
                    | StreamEvent::ToolCallStart { .. }
                    | StreamEvent::ToolCallDelta { .. }
                    | StreamEvent::ToolCallEnd { .. }
                    | StreamEvent::WebSearchStart { .. }
                    | StreamEvent::WebSearchEnd { .. },
                ) => {}
            }
        }
        Err(ProviderError::Check(Failure::new(
            FailureReason::Internal,
            "connection check: the adapter stream ended without a reply or an error".to_owned(),
        )))
    }
}
