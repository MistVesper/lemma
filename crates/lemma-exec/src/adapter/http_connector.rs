use lemma_core::{ApiFormat, Connector, ContextWindowRegistry, Endpoint, ModelError};

use crate::adapter::anthropic_messages::AnthropicMessages;
use crate::adapter::gemini_generate::GeminiGenerate;
use crate::adapter::http_transport::HttpTransport;
use crate::adapter::model_adapter::ModelAdapter;
use crate::adapter::models;
use crate::adapter::models_dev;
use crate::adapter::open_ai_compatible::OpenAiCompatible;
use crate::adapter::open_ai_responses::OpenAiResponses;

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
            ApiFormat::OpenAiCompatible => {
                ModelAdapter::open_ai(OpenAiCompatible::new(transport, endpoint))
            }
            ApiFormat::OpenAiResponses => {
                ModelAdapter::open_ai_responses(OpenAiResponses::new(transport, endpoint))
            }
            ApiFormat::Anthropic => {
                ModelAdapter::anthropic(AnthropicMessages::new(transport, endpoint))
            }
            ApiFormat::Gemini => ModelAdapter::gemini(GeminiGenerate::new(transport, endpoint)),
        }
    }

    async fn list_models(&self, endpoint: Endpoint) -> Result<Vec<String>, ModelError> {
        models::list_models(&self.transport, endpoint).await
    }

    async fn fetch_context_windows(&self) -> Result<ContextWindowRegistry, ModelError> {
        models_dev::fetch_context_windows(&self.transport).await
    }
}
