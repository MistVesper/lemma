use lemma_core::ApiFormat;
use lemma_http::HttpTransport;

use crate::anthropic_messages::AnthropicMessages;
use crate::endpoint::Endpoint;
use crate::event_stream::BoxEventStream;
use crate::google_generative_ai::GoogleGenerativeAi;
use crate::model_error::ModelError;
use crate::model_request::ModelRequest;
use crate::openai_chat_completions::OpenAiChatCompletions;
use crate::openai_responses::OpenAiResponses;
#[cfg(feature = "test-util")]
use crate::scripted_model::ScriptedModel;

/// The model protocol of one [`Endpoint`], bound to its URL and credentials.
#[derive(Debug)]
pub struct ModelAdapter(Protocol);

#[derive(Debug)]
enum Protocol {
    OpenAiChatCompletions(OpenAiChatCompletions),
    OpenAiResponses(OpenAiResponses),
    AnthropicMessages(AnthropicMessages),
    GoogleGenerativeAi(GoogleGenerativeAi),
    #[cfg(feature = "test-util")]
    Scripted(ScriptedModel),
}

impl ModelAdapter {
    pub(crate) fn new(transport: HttpTransport, endpoint: Endpoint) -> Self {
        Self(match endpoint.api_format {
            ApiFormat::OpenAiChatCompletions => {
                Protocol::OpenAiChatCompletions(OpenAiChatCompletions::new(transport, endpoint))
            }
            ApiFormat::OpenAiResponses => {
                Protocol::OpenAiResponses(OpenAiResponses::new(transport, endpoint))
            }
            ApiFormat::AnthropicMessages => {
                Protocol::AnthropicMessages(AnthropicMessages::new(transport, endpoint))
            }
            ApiFormat::GoogleGenerativeAi => {
                Protocol::GoogleGenerativeAi(GoogleGenerativeAi::new(transport, endpoint))
            }
        })
    }

    /// Creates an adapter whose model calls `answer` answers.
    #[cfg(feature = "test-util")]
    #[must_use]
    pub fn scripted<R>(answer: impl Fn(ModelRequest) -> R + Send + Sync + 'static) -> Self
    where
        R: Future<Output = Result<BoxEventStream, ModelError>> + Send + 'static,
    {
        Self(Protocol::Scripted(ScriptedModel::new(answer)))
    }

    /// Establishes the upstream connection of a streaming model call and
    /// yields its event stream.
    ///
    /// # Errors
    ///
    /// [`ModelError`] when the request cannot be sent or the provider refuses it.
    pub async fn stream(&self, request: ModelRequest) -> Result<BoxEventStream, ModelError> {
        match &self.0 {
            Protocol::OpenAiChatCompletions(adapter) => adapter.stream(request).await,
            Protocol::OpenAiResponses(adapter) => adapter.stream(request).await,
            Protocol::AnthropicMessages(adapter) => adapter.stream(request).await,
            Protocol::GoogleGenerativeAi(adapter) => adapter.stream(request).await,
            #[cfg(feature = "test-util")]
            Protocol::Scripted(model) => model.stream(request).await,
        }
    }
}
