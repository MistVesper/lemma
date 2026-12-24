#![deny(clippy::wildcard_enum_match_arm)]

use std::time::Duration;

use futures::StreamExt;
use lemma_core::{
    Adapter, Connector, ContentBlock, Failure, FailureReason, Message, ModelRequest, StreamEvent,
    TextContent, TurnParams, WebSearchMode,
};
use tokio::time;
use uuid::Uuid;

use crate::provider::provider_error::ProviderError;

use super::live_connection;
use super::providers::ProviderService;

const CHECK_PROMPT: &str = "ping";
const CHECK_TIMEOUT: Duration = Duration::from_secs(10);

impl<C: Connector> ProviderService<C> {
    /// Sends a one-message generation request for `model` through a stored
    /// provider and succeeds once the model emits a text or thinking delta or
    /// finishes its reply.
    ///
    /// # Errors
    ///
    /// [`ProviderError::ModelRequired`] when `model` is blank,
    /// [`ProviderError::NotFound`] when no such provider exists,
    /// [`ProviderError::ModelNotFound`] when the provider does not list the model, and
    /// [`ProviderError::Check`] carrying the adapter's failure when the upstream
    /// call fails or the stream breaks the adapter contract, or
    /// [`FailureReason::ProviderTimeout`] when neither happens within 10 seconds.
    pub async fn check(&self, id: Uuid, model: &str) -> Result<(), ProviderError> {
        let model = model.trim();
        if model.is_empty() {
            return Err(ProviderError::ModelRequired);
        }
        let provider = self.find_verified_provider(id).await?;
        let active = &provider.active;
        let Some(target) = active.models.iter().find(|entry| entry.id == model) else {
            return Err(ProviderError::ModelNotFound);
        };
        let plan = target.resolve_turn(
            active.api_format,
            WebSearchMode::Off,
            &TurnParams::ModelDefaults,
        );
        let endpoint = live_connection::endpoint(&provider);
        let request = ModelRequest {
            model: model.to_owned(),
            session_id: None,
            step: 0,
            system_prompt: None,
            messages: vec![Message::User {
                content: vec![ContentBlock::Text(TextContent {
                    text: CHECK_PROMPT.to_owned(),
                })],
                context_update: None,
            }],
            tools: Vec::new(),
            capabilities: plan.capabilities,
            wire: plan.wire,
        };
        let adapter = self.connector.connect(endpoint);
        time::timeout(CHECK_TIMEOUT, first_answer(&adapter, request))
            .await
            .unwrap_or_else(|_| {
                Err(Failure::new(
                    FailureReason::ProviderTimeout,
                    format!("connection check: no answer within {CHECK_TIMEOUT:?}"),
                ))
            })
            .map_err(ProviderError::Check)
    }
}

async fn first_answer(adapter: &impl Adapter, request: ModelRequest) -> Result<(), Failure> {
    let mut events = adapter.stream(request).await.map_err(|e| e.failure)?;
    while let Some(event) = events.next().await {
        match event.map_err(|e| e.failure)? {
            StreamEvent::TextDelta { .. }
            | StreamEvent::ThinkingDelta { .. }
            | StreamEvent::Done { .. } => return Ok(()),
            StreamEvent::TextStart
            | StreamEvent::TextEnd
            | StreamEvent::ThinkingStart
            | StreamEvent::ThinkingEnd { .. }
            | StreamEvent::ToolCallStart { .. }
            | StreamEvent::ToolCallDelta { .. }
            | StreamEvent::ToolCallEnd { .. }
            | StreamEvent::WebSearchStart { .. }
            | StreamEvent::WebSearchEnd { .. } => {}
        }
    }
    Err(Failure::new(
        FailureReason::Internal,
        "connection check: the adapter stream ended without a reply or an error".to_owned(),
    ))
}
