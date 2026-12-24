use lemma_core::{ApiFormat, Connector, Endpoint, ModelError, ModelRegistry};

use crate::adapter::anthropic_messages::AnthropicMessages;
use crate::adapter::google_generative_ai::GoogleGenerativeAi;
use crate::adapter::http_transport::HttpTransport;
use crate::adapter::model_adapter::ModelAdapter;
use crate::adapter::models;
use crate::adapter::models_dev;
use crate::adapter::openai_chat_completions::OpenAiChatCompletions;
use crate::adapter::openai_responses::OpenAiResponses;

/// Binds endpoints to the adapter for their API format, all sending
/// HTTP through one transport.
#[derive(Debug, Clone)]
pub struct HttpConnector<T> {
    transport: T,
}

impl<T: HttpTransport> HttpConnector<T> {
    /// Creates the connector over `transport`.
    pub fn new(transport: T) -> Self {
        Self { transport }
    }
}

impl<T: HttpTransport> Connector for HttpConnector<T> {
    type Adapter = ModelAdapter<T>;

    fn connect(&self, endpoint: Endpoint) -> ModelAdapter<T> {
        let transport = self.transport.clone();
        match endpoint.api_format {
            ApiFormat::OpenAiChatCompletions => ModelAdapter::openai_chat_completions(
                OpenAiChatCompletions::new(transport, endpoint),
            ),
            ApiFormat::OpenAiResponses => {
                ModelAdapter::openai_responses(OpenAiResponses::new(transport, endpoint))
            }
            ApiFormat::AnthropicMessages => {
                ModelAdapter::anthropic_messages(AnthropicMessages::new(transport, endpoint))
            }
            ApiFormat::GoogleGenerativeAi => {
                ModelAdapter::google_generative_ai(GoogleGenerativeAi::new(transport, endpoint))
            }
        }
    }

    async fn list_models(&self, endpoint: Endpoint) -> Result<Vec<String>, ModelError> {
        models::list_models(&self.transport, endpoint).await
    }

    async fn fetch_model_registry(&self) -> Result<ModelRegistry, ModelError> {
        models_dev::fetch_model_registry(&self.transport).await
    }
}
