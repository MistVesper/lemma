use std::fmt::{self, Debug, Formatter};
use std::sync::Arc;

use crate::endpoint::Endpoint;
use crate::model_adapter::ModelAdapter;

/// Binds endpoints to scripted adapters in tests.
#[derive(Clone)]
pub(crate) struct ScriptedEndpoints(Arc<dyn Fn(Endpoint) -> ModelAdapter + Send + Sync>);

impl ScriptedEndpoints {
    pub(crate) fn new(connect: impl Fn(Endpoint) -> ModelAdapter + Send + Sync + 'static) -> Self {
        Self(Arc::new(connect))
    }

    pub(crate) fn connect(&self, endpoint: Endpoint) -> ModelAdapter {
        (self.0)(endpoint)
    }
}

impl Debug for ScriptedEndpoints {
    fn fmt(&self, f: &mut Formatter<'_>) -> fmt::Result {
        f.write_str("ScriptedEndpoints")
    }
}
