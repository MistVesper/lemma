use lemma_http::HttpTransport;

use crate::endpoint::Endpoint;
use crate::model_adapter::ModelAdapter;
use crate::model_error::ModelError;
use crate::models;
#[cfg(feature = "test-util")]
use crate::scripted_endpoints::ScriptedEndpoints;

/// Binds endpoints to the adapter for their API format and lists their models, all through one
/// transport.
#[derive(Debug, Clone)]
pub struct LlmClient {
    transport: HttpTransport,
    #[cfg(feature = "test-util")]
    script: Option<ScriptedEndpoints>,
}

impl LlmClient {
    /// Creates the client over `transport`.
    #[must_use]
    pub fn new(transport: HttpTransport) -> Self {
        Self {
            transport,
            #[cfg(feature = "test-util")]
            script: None,
        }
    }

    /// Creates a client that lists models over `transport` and binds endpoints to the adapters
    /// `connect` returns.
    #[cfg(feature = "test-util")]
    #[must_use]
    pub fn scripted(
        transport: HttpTransport,
        connect: impl Fn(Endpoint) -> ModelAdapter + Send + Sync + 'static,
    ) -> Self {
        Self {
            transport,
            script: Some(ScriptedEndpoints::new(connect)),
        }
    }

    /// Returns the adapter for `endpoint`'s API format, bound to its URL and key.
    #[must_use]
    pub fn connect(&self, endpoint: Endpoint) -> ModelAdapter {
        #[cfg(feature = "test-util")]
        if let Some(script) = &self.script {
            return script.connect(endpoint);
        }
        ModelAdapter::new(self.transport.clone(), endpoint)
    }

    /// Fetches the model ids `endpoint` reports.
    ///
    /// # Errors
    ///
    /// [`ModelError`] when the request fails or the answer is no model list of the API format.
    pub async fn list_models(&self, endpoint: Endpoint) -> Result<Vec<String>, ModelError> {
        models::list_models(&self.transport, endpoint).await
    }
}
