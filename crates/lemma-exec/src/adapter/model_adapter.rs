use lemma_core::{Adapter, BoxEventStream, ModelError, ModelRequest};

use crate::adapter::anthropic_messages::AnthropicMessages;
use crate::adapter::google_generative_ai::GoogleGenerativeAi;
use crate::adapter::http_transport::HttpTransport;
use crate::adapter::openai_chat_completions::OpenAiChatCompletions;
use crate::adapter::openai_responses::OpenAiResponses;

/// The adapter [`HttpConnector`](crate::adapter::HttpConnector) binds an endpoint to.
#[derive(Debug)]
pub struct ModelAdapter<T>(Inner<T>);

#[derive(Debug)]
enum Inner<T> {
    OpenAiChatCompletions(OpenAiChatCompletions<T>),
    OpenAiResponses(OpenAiResponses<T>),
    AnthropicMessages(AnthropicMessages<T>),
    GoogleGenerativeAi(GoogleGenerativeAi<T>),
}

impl<T: HttpTransport> ModelAdapter<T> {
    pub(crate) fn openai_chat_completions(adapter: OpenAiChatCompletions<T>) -> Self {
        Self(Inner::OpenAiChatCompletions(adapter))
    }

    pub(crate) fn openai_responses(adapter: OpenAiResponses<T>) -> Self {
        Self(Inner::OpenAiResponses(adapter))
    }

    pub(crate) fn anthropic_messages(adapter: AnthropicMessages<T>) -> Self {
        Self(Inner::AnthropicMessages(adapter))
    }

    pub(crate) fn google_generative_ai(adapter: GoogleGenerativeAi<T>) -> Self {
        Self(Inner::GoogleGenerativeAi(adapter))
    }
}

impl<T: HttpTransport> Adapter for ModelAdapter<T> {
    async fn stream(&self, req: ModelRequest) -> Result<BoxEventStream, ModelError> {
        match &self.0 {
            Inner::OpenAiChatCompletions(adapter) => adapter.stream(req).await,
            Inner::OpenAiResponses(adapter) => adapter.stream(req).await,
            Inner::AnthropicMessages(adapter) => adapter.stream(req).await,
            Inner::GoogleGenerativeAi(adapter) => adapter.stream(req).await,
        }
    }
}
