use std::collections::VecDeque;
use std::future;
use std::sync::{Arc, Mutex};

use futures::stream;
use lemma_engine::adapter::{ByteStream, HttpTransport};
use lemma_engine::model::ModelError;
use serde_json::Value;

#[derive(Debug, Clone, PartialEq)]
pub(crate) struct Sent {
    pub(crate) url: String,
    pub(crate) headers: Vec<(String, String)>,
    pub(crate) body: Option<Value>,
}

#[derive(Debug)]
pub(crate) enum Reply {
    Chunks(Vec<Result<String, String>>),
    Refused(String),
    Hang,
}

impl Reply {
    pub(crate) fn body(body: &(impl ToString + ?Sized)) -> Self {
        Self::Chunks(vec![Ok(body.to_string())])
    }

    pub(crate) fn sse(payloads: &[&str]) -> Self {
        Self::body(&payloads.iter().map(|payload| format!("data: {payload}\n\n")).collect::<String>())
    }
}

#[derive(Debug, Clone, Default)]
pub(crate) struct ScriptedTransport {
    replies: Arc<Mutex<VecDeque<Reply>>>,
    sent: Arc<Mutex<Vec<Sent>>>,
}

impl ScriptedTransport {
    pub(crate) fn new(replies: impl IntoIterator<Item = Reply>) -> Self {
        Self { replies: Arc::new(Mutex::new(replies.into_iter().collect())), sent: Arc::default() }
    }

    pub(crate) fn sent(&self) -> Vec<Sent> {
        self.sent.lock().unwrap().clone()
    }

    async fn answer(
        &self,
        url: String,
        headers: Vec<(String, String)>,
        body: Option<Value>,
    ) -> Result<Vec<Result<String, String>>, ModelError> {
        self.sent.lock().unwrap().push(Sent { url, headers, body });
        let reply = self.replies.lock().unwrap().pop_front().expect("a scripted reply");
        match reply {
            Reply::Chunks(chunks) => Ok(chunks),
            Reply::Refused(message) => Err(ModelError::new(message)),
            Reply::Hang => future::pending().await,
        }
    }
}

impl HttpTransport for ScriptedTransport {
    async fn post_stream(
        &self,
        url: String,
        headers: Vec<(String, String)>,
        body: Value,
    ) -> Result<ByteStream, ModelError> {
        let chunks = self.answer(url, headers, Some(body)).await?;
        Ok(Box::pin(stream::iter(
            chunks.into_iter().map(|chunk| chunk.map(String::into_bytes).map_err(ModelError::new)),
        )))
    }

    async fn get_json(&self, url: String, headers: Vec<(String, String)>) -> Result<Value, ModelError> {
        let text = self.get_text(url, headers).await?;
        Ok(serde_json::from_str(&text).unwrap())
    }

    async fn get_text(&self, url: String, headers: Vec<(String, String)>) -> Result<String, ModelError> {
        let chunks = self.answer(url, headers, None).await?;
        chunks.into_iter().collect::<Result<String, String>>().map_err(ModelError::new)
    }
}
