use futures::StreamExt;
use uuid::Uuid;

use lemma_core::{
    Adapter, Connector, ContentBlock, Message, ModelRequest, StreamEvent, TextContent, TurnParams,
    WebSearchMode,
};

use crate::provider::provider_error::ProviderError;
use crate::provider::provider_model::ProviderModel;

use super::providers::ProviderService;

const CHECK_PROMPT: &str = "ping";

impl<C: Connector> ProviderService<C> {
    /// Sends a one-message generation request for `model` through a stored
    /// provider and succeeds once the model emits a content delta or completes.
    ///
    /// # Errors
    ///
    /// [`ProviderError::ModelRequired`] when `model` is blank,
    /// [`ProviderError::NotFound`] when no such provider exists,
    /// [`ProviderError::KeyUnreadable`] when opening the key fails,
    /// [`ProviderError::Check`] when the upstream call fails, and
    /// [`ProviderError::Store`] when the database fails.
    pub async fn check(&self, id: Uuid, model: &str) -> Result<(), ProviderError> {
        let model = model.trim();
        if model.is_empty() {
            return Err(ProviderError::ModelRequired);
        }
        let row = self.find_verified_row(id).await?;
        let unlisted;
        let target = match row.models.iter().find(|entry| entry.id == model) {
            Some(entry) => entry,
            None => {
                unlisted = ProviderModel::simple(model, row.api_format, true);
                &unlisted
            }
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
            .map_err(|e| ProviderError::Check(e.message))?;
        while let Some(event) = events.next().await {
            match event {
                Err(e) => return Err(ProviderError::Check(e.message)),
                Ok(StreamEvent::TextDelta { .. })
                | Ok(StreamEvent::ThinkingDelta { .. })
                | Ok(StreamEvent::Done { .. }) => return Ok(()),
                Ok(_) => {}
            }
        }
        Err(ProviderError::Check(
            "stream ended without a response".to_owned(),
        ))
    }
}
