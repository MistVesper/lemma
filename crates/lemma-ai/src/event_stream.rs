use std::pin::Pin;

use futures::Stream;

use crate::model_error::ModelError;
use crate::stream_event::StreamEvent;

/// Stream of canonical generation events produced by an adapter.
pub type BoxEventStream = Pin<Box<dyn Stream<Item = Result<StreamEvent, ModelError>> + Send>>;
