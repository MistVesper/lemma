#![deny(clippy::wildcard_enum_match_arm)]

use std::time::Duration;

use futures::StreamExt;
use lemma_ai::{ModelAdapter, ModelRequest, StreamEvent};
use lemma_core::{
    ContentBlock, Failure, FailureReason, Message, TextContent, TurnParams, WebSearchMode,
};
use tokio::time;

use crate::provider_error::ProviderError;

use super::providers::ProviderService;

const CHECK_PROMPT: &str = "ping";
const CHECK_TIMEOUT: Duration = Duration::from_secs(20);

impl ProviderService {
    /// Sends a one-message generation request for `model` through an
    /// endpoint and succeeds once the model emits a text or thinking delta or
    /// finishes its reply.
    ///
    /// # Errors
    ///
    /// [`ProviderError::ModelRequired`] when `model` is blank,
    /// [`ProviderError::NotFound`] when no such endpoint exists,
    /// [`ProviderError::ModelNotFound`] when the endpoint does not list the model, and
    /// [`ProviderError::Check`] carrying the adapter's failure when the upstream
    /// call fails or the stream breaks the adapter contract, or
    /// [`FailureReason::ProviderTimeout`] when neither happens within 20 seconds.
    pub async fn check(&self, endpoint_id: &str, model: &str) -> Result<(), ProviderError> {
        let model = model.trim();
        if model.is_empty() {
            return Err(ProviderError::ModelRequired);
        }
        let endpoint = self.find_endpoint(endpoint_id).await?;
        let mut models = endpoint.settings.models.iter();
        let target = models
            .find(|entry| entry.id == model)
            .ok_or(ProviderError::ModelNotFound)?;
        let plan = target.resolve_turn(
            endpoint.api_format,
            WebSearchMode::Off,
            &TurnParams::ModelDefaults,
        );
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
        let adapter = self.client.connect(endpoint.into_connection());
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

async fn first_answer(adapter: &ModelAdapter, request: ModelRequest) -> Result<(), Failure> {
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
