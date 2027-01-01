#![allow(dead_code)]

use std::path::{Path, PathBuf};
use std::sync::{Arc, Mutex, PoisonError};
use std::time::SystemTime;
use std::{fs, future, io};

use bytes::Bytes;
use lemma_core::{Failure, FailureReason};
use lemma_http::{
    BoxResponse, ByteStream, FakeTransport, HttpTransport, Revalidated, TransportError,
};
use lemma_provider::{CatalogFile, ModelRegistry, RegistryModel};
use serde_json::{Value, json};

pub(crate) fn cache_path(data_dir: &Path) -> PathBuf {
    data_dir.join("cache").join("model_registry.json")
}

/// Stores `content` as the cached model catalog of `data_dir`.
pub(crate) fn write_cache(data_dir: &Path, content: &[u8]) -> io::Result<()> {
    fs::create_dir_all(data_dir.join("cache"))?;
    fs::write(cache_path(data_dir), content)
}

/// Caches `registry` in `data_dir` as fetched now, which is newer than the bundled snapshot.
pub(crate) fn seed_catalog(data_dir: &Path, registry: &ModelRegistry) -> io::Result<()> {
    let file = CatalogFile::new(Arc::new(registry.clone()), SystemTime::now(), None);
    write_cache(data_dir, &serde_json::to_vec(&file)?)
}

#[derive(Debug, Clone, PartialEq)]
pub(crate) struct Sent {
    pub(crate) url: String,
    pub(crate) headers: Vec<(String, String)>,
}

/// How models.dev answers.
#[derive(Debug, Clone, Default)]
enum ModelsDev {
    #[default]
    Unreachable,
    Serving {
        body: String,
        etag: Option<String>,
    },
    Refusing {
        status: u16,
        body: String,
    },
    Silent,
}

/// A network with models.dev and vendors that list one model and refuse to generate; clones share
/// the record of requests. A host named `unreachable` never answers.
#[derive(Debug, Clone, Default)]
pub(crate) struct FakeNetwork {
    models_dev: ModelsDev,
    sent: Arc<Mutex<Vec<Sent>>>,
}

impl FakeNetwork {
    /// Without models.dev.
    pub(crate) fn offline() -> Self {
        Self::default()
    }

    /// Where models.dev serves `body` without an entity tag.
    pub(crate) fn serving(body: &str) -> Self {
        Self::answering(ModelsDev::Serving {
            body: body.to_owned(),
            etag: None,
        })
    }

    /// Where models.dev publishes `registry` with the entity tag `etag`, and answers 304 to a
    /// request naming it.
    pub(crate) fn publishing(registry: &ModelRegistry, etag: &str) -> Self {
        Self::answering(ModelsDev::Serving {
            body: document(registry).to_string(),
            etag: Some(etag.to_owned()),
        })
    }

    /// Where models.dev answers with `status` and `body`.
    pub(crate) fn refusing(status: u16, body: &str) -> Self {
        Self::answering(ModelsDev::Refusing {
            status,
            body: body.to_owned(),
        })
    }

    /// Where models.dev accepts requests and never answers.
    pub(crate) fn silent() -> Self {
        Self::answering(ModelsDev::Silent)
    }

    fn answering(models_dev: ModelsDev) -> Self {
        Self {
            models_dev,
            sent: Arc::default(),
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
        _max_bytes: usize,
    ) -> BoxResponse<'_, Bytes> {
        self.record(url, headers);
        Box::pin(async { Err(unreachable("connection refused")) })
    }

    /// Records `etag` as the `If-None-Match` header the real transport sends.
    fn get_revalidated(
        &self,
        url: String,
        mut headers: Vec<(String, String)>,
        max_bytes: usize,
        etag: Option<String>,
    ) -> BoxResponse<'_, Revalidated> {
        headers.extend(
            etag.iter()
                .map(|etag| ("If-None-Match".to_owned(), etag.clone())),
        );
        self.record(url, headers);
        Box::pin(async move {
            match self.models_dev.clone() {
                ModelsDev::Unreachable => Err(unreachable("models.dev unreachable")),
                ModelsDev::Refusing { status, body } => {
                    Err(TransportError::Status { status, body })
                }
                ModelsDev::Silent => future::pending().await,
                ModelsDev::Serving { etag: current, .. }
                    if current.is_some() && current == etag =>
                {
                    Ok(Revalidated::NotModified)
                }
                ModelsDev::Serving { body, .. } if body.len() > max_bytes => {
                    Err(TransportError::Classified(Failure::new(
                        FailureReason::ProviderFailure,
                        format!("response exceeds {max_bytes}-byte limit"),
                    )))
                }
                ModelsDev::Serving { body, etag } => Ok(Revalidated::Modified {
                    body: Bytes::from(body),
                    etag,
                }),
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
