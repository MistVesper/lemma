use futures::StreamExt;
use uuid::Uuid;

use lemma_core::{ContentBlock, Message, TextContent};
use lemma_model::{Adapter, Connector, ModelRequest, RequestOptions, WebSearchMode};

use crate::provider_error::ProviderError;
use crate::provider_model::ModelFeatures;

use super::providers::ProviderService;

const CHECK_PROMPT: &str = "ping";

impl<C: Connector> ProviderService<C> {
    /// Sends a one-message generation request for `model` through a stored
    /// provider and succeeds once the model starts answering.
    ///
    /// # Errors
    ///
    /// [`ProviderError::ModelRequired`] when `model` is blank,
    /// [`ProviderError::NotFound`] when no such provider exists,
    /// [`ProviderError::Crypto`] when opening the key fails,
    /// [`ProviderError::Check`] when the upstream call fails, and
    /// [`ProviderError::Store`] when the database fails.
    pub async fn check(&self, id: Uuid, model: &str) -> Result<(), ProviderError> {
        let model = model.trim();
        if model.is_empty() {
            return Err(ProviderError::ModelRequired);
        }
        let row = self.find_verified_row(id).await?;
        let unlisted;
        let features = match row.models.iter().find(|entry| entry.id == model) {
            Some(entry) => &entry.features,
            None => {
                unlisted = ModelFeatures::unlisted(row.api_format);
                &unlisted
            }
        };
        let resolved = features.resolve_turn(WebSearchMode::Off, &RequestOptions::None);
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
            openai_chat: resolved.openai_chat,
            openai_responses: resolved.openai_responses,
            anthropic: resolved.anthropic,
            gemini: resolved.gemini,
        };
        let mut events = self
            .connector
            .connect(endpoint)
            .stream(request)
            .await
            .map_err(|e| ProviderError::Check(e.message))?;
        match events.next().await {
            Some(event) => event
                .map(|_| ())
                .map_err(|e| ProviderError::Check(e.message)),
            None => Err(ProviderError::Check(
                "stream ended without a response".to_owned(),
            )),
        }
    }
}
