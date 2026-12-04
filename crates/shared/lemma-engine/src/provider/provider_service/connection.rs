use futures::StreamExt;
use uuid::Uuid;

use crate::model::{
    Adapter, ApiFormat, Connector, ContentBlock, Endpoint, Message, ModelError, ModelRequest, TextContent,
};
use crate::provider::provider_service::providers::ProviderRow;
use crate::provider::{ProviderError, ProviderService, ProviderSource, preset};

/// A provider adapter bound for one turn.
#[derive(Debug)]
pub struct ProviderBinding<A> {
    pub adapter: A,
    /// The format the turn uses and records on its assistant messages.
    pub api_format: ApiFormat,
    pub tool_calling: bool,
}

impl<C: Connector> ProviderService<C> {
    /// A custom provider always uses its own format; a predefined one uses `previous_api_format`
    /// when it serves it, else its default. A model the provider does not list calls tools.
    pub async fn bind(
        &self,
        id: Uuid,
        model: &str,
        previous_api_format: Option<ApiFormat>,
    ) -> Result<ProviderBinding<C::Adapter>, ProviderError> {
        let row = self.find_row(id).await?;
        let (api_format, tool_calling) = match row.source {
            ProviderSource::Custom => (
                row.api_format,
                row.models.iter().find(|entry| entry.id == model).is_none_or(|entry| entry.tool_calling),
            ),
            ProviderSource::Predefined => {
                let preset = preset::find(&row.identifier).ok_or(ProviderError::NotFound)?;
                let previous = previous_api_format.filter(|format| preset.base_url(*format).is_some());
                (previous.unwrap_or(row.api_format), preset.tool_calling(model))
            }
        };
        let endpoint = self.endpoint(&row, api_format)?;
        Ok(ProviderBinding { adapter: self.connector.connect(endpoint), api_format, tool_calling })
    }

    /// The live model list of a custom provider.
    pub async fn fetch_models(&self, id: Uuid) -> Result<Vec<String>, ProviderError> {
        let row = self.find_row(id).await?;
        if row.source != ProviderSource::Custom {
            return Err(ProviderError::NotFound);
        }
        let endpoint = self.endpoint(&row, row.api_format)?;
        self.connector.list_models(endpoint).await.map_err(|e| ProviderError::Fetch(e.message))
    }

    /// Sends "ping" to `model` and succeeds once the model starts answering.
    pub async fn check(&self, id: Uuid, model: &str) -> Result<(), ProviderError> {
        let model = model.trim();
        if model.is_empty() {
            return Err(ProviderError::ModelRequired);
        }
        let row = self.find_row(id).await?;
        let endpoint = self.endpoint(&row, row.api_format)?;
        let content = vec![ContentBlock::Text(TextContent { text: "ping".to_owned() })];
        let messages = vec![Message::User { content }];
        let request = ModelRequest { model: model.to_owned(), system_prompt: None, messages, tools: Vec::new() };
        let failed = |e: ModelError| ProviderError::Check(e.message);
        let mut events = self.connector.connect(endpoint).stream(request).await.map_err(failed)?;
        match events.next().await {
            Some(event) => event.map(|_| ()).map_err(failed),
            None => Err(ProviderError::Check("stream ended without a response".to_owned())),
        }
    }

    fn endpoint(&self, row: &ProviderRow, api_format: ApiFormat) -> Result<Endpoint, ProviderError> {
        let (base_url, api_path, models_path) = match row.source {
            ProviderSource::Custom => (row.base_url.clone(), row.api_path.clone(), row.models_path.clone()),
            ProviderSource::Predefined => {
                let preset = preset::find(&row.identifier).ok_or(ProviderError::NotFound)?;
                let base_url = preset.base_url(api_format).ok_or(ProviderError::ApiFormatInvalid)?;
                (base_url.to_owned(), String::new(), String::new())
            }
        };
        let api_key = self.open_key(&row.api_key)?;
        Ok(Endpoint { api_format, base_url, api_key, api_path, models_path })
    }
}
