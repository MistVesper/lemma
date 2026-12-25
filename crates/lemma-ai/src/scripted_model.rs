use std::fmt::{self, Debug, Formatter};

use futures::future::BoxFuture;

use crate::event_stream::BoxEventStream;
use crate::model_error::ModelError;
use crate::model_request::ModelRequest;

type Answer = BoxFuture<'static, Result<BoxEventStream, ModelError>>;

/// Answers model calls in tests in place of a provider.
pub(crate) struct ScriptedModel(Box<dyn Fn(ModelRequest) -> Answer + Send + Sync>);

impl ScriptedModel {
    pub(crate) fn new<R>(answer: impl Fn(ModelRequest) -> R + Send + Sync + 'static) -> Self
    where
        R: Future<Output = Result<BoxEventStream, ModelError>> + Send + 'static,
    {
        Self(Box::new(move |request| Box::pin(answer(request))))
    }

    pub(crate) async fn stream(&self, request: ModelRequest) -> Result<BoxEventStream, ModelError> {
        (self.0)(request).await
    }
}

impl Debug for ScriptedModel {
    fn fmt(&self, f: &mut Formatter<'_>) -> fmt::Result {
        f.write_str("ScriptedModel")
    }
}
