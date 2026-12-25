#![allow(dead_code)]

use std::sync::{Arc, Mutex, PoisonError};

use bytes::Bytes;
use lemma_core::{Failure, FailureReason};
use lemma_http::{BoxResponse, ByteStream, FakeTransport, HttpTransport, TransportError};
use lemma_provider::{ModelRegistry, RegistryModel};
use serde_json::{Value, json};
use tokio::task;

#[derive(Debug, Clone, PartialEq)]
pub(crate) struct Sent {
    pub(crate) url: String,
    pub(crate) headers: Vec<(String, String)>,
}

/// A network with models.dev and vendors that list one model and refuse to generate; clones share
/// the record of requests. A host named `unreachable` never answers.
#[derive(Debug, Clone, Default)]
pub(crate) struct FakeNetwork {
    registry: Option<Result<String, (u16, String)>>,
    sent: Arc<Mutex<Vec<Sent>>>,
}

impl FakeNetwork {
    /// Without models.dev.
    pub(crate) fn offline() -> Self {
        Self::default()
    }

    /// Where models.dev serves `body`.
    pub(crate) fn serving(body: &str) -> Self {
        Self {
            registry: Some(Ok(body.to_owned())),
            ..Self::default()
        }
    }

    /// Where models.dev publishes `registry`.
    pub(crate) fn publishing(registry: &ModelRegistry) -> Self {
        Self::serving(&document(registry).to_string())
    }

    /// Where models.dev answers with `status` and `body`.
    pub(crate) fn refusing(status: u16, body: &str) -> Self {
        Self {
            registry: Some(Err((status, body.to_owned()))),
            ..Self::default()
        }
    }

    pub(crate) fn transport(&self) -> HttpTransport {
        HttpTransport::fake(self.clone())
    }

    pub(crate) fn sent(&self) -> Vec<Sent> {
        self.sent
            .lock()
            .unwrap_or_else(PoisonError::into_inner)
            .clone()
    }

    fn record(&self, url: String, headers: Vec<(String, String)>) {
        self.sent
            .lock()
            .unwrap_or_else(PoisonError::into_inner)
            .push(Sent { url, headers });
    }
}

impl FakeTransport for FakeNetwork {
    fn post_stream(
        &self,
        url: String,
        headers: Vec<(String, String)>,
        _body: Bytes,
    ) -> BoxResponse<'_, ByteStream> {
        self.record(url, headers);
        Box::pin(async { Err(unreachable("connection refused")) })
    }

    fn get_json(&self, url: String, headers: Vec<(String, String)>) -> BoxResponse<'_, Value> {
        let answer = if url.contains("unreachable") {
            Err(unreachable("connection refused"))
        } else {
            Ok(json!({ "data": [{ "id": "listed" }] }))
        };
        self.record(url, headers);
        Box::pin(async { answer })
    }

    fn get_bytes(
        &self,
        url: String,
        headers: Vec<(String, String)>,
        max_bytes: usize,
    ) -> BoxResponse<'_, Bytes> {
        self.record(url, headers);
        Box::pin(async move {
            task::yield_now().await;
            match self.registry.clone() {
                None => Err(unreachable("models.dev unreachable")),
                Some(Err((status, body))) => Err(TransportError::Status { status, body }),
                Some(Ok(body)) if body.len() > max_bytes => {
                    Err(TransportError::Classified(Failure::new(
                        FailureReason::ProviderFailure,
                        format!("response exceeds {max_bytes}-byte limit"),
                    )))
                }
                Some(Ok(body)) => Ok(Bytes::from(body)),
            }
        })
    }
}

fn unreachable(detail: &str) -> TransportError {
    TransportError::Classified(Failure::new(
        FailureReason::ProviderUnreachable,
        detail.to_owned(),
    ))
}

/// The document from which `registry` is read; every model of a provider names its first API URL.
fn document(registry: &ModelRegistry) -> Value {
    let providers = registry.providers.iter().enumerate().map(|(index, entry)| {
        let models = entry
            .models
            .iter()
            .map(|(id, model)| (id.clone(), published(model, entry.api_urls.first())));
        let models: Value = models.collect();
        (format!("provider-{index}"), json!({ "models": models }))
    });
    providers.collect()
}

fn published(model: &RegistryModel, api_url: Option<&String>) -> Value {
    let inputs: Vec<_> = [
        ("image", model.image_input),
        ("audio", model.audio_input),
        ("video", model.video_input),
        ("pdf", model.file_input),
    ]
    .into_iter()
    .filter_map(|(media, accepted)| accepted.then_some(media))
    .collect();
    let reasoning = model.reasoning.as_ref().map(|reasoning| {
        json!({
            "supported": true,
            "toggle": reasoning.toggle,
            "effort": reasoning.efforts,
            "budget": reasoning
                .budget
                .map(|budget| json!({ "min": budget.min, "max": budget.max })),
        })
    });
    json!({
        "limit": { "context": model.context_window, "output": model.max_output_tokens },
        "modalities": { "input": inputs },
        "tool_call": model.tool_call,
        "release_date": model.release_date,
        "family": model.family,
        "capabilities": { "reasoning": reasoning },
        "api": { "chat-completions": {
            "base_url": api_url,
            "compatibility": { "reasoning_field": model.reasoning_field },
        } },
    })
}
