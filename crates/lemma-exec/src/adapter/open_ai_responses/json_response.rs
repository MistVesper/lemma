use std::mem;

use futures::stream;

use lemma_core::{BoxEventStream, ModelError};
use lemma_core::{StopReason, StreamEvent};

use crate::adapter::error;
use crate::adapter::http_transport::{self, ByteStream};

use super::event::ResponseSnapshot;
use super::parser::Parser;
use super::web_search::SearchTracker;

pub(super) async fn parse(bytes: ByteStream) -> Result<BoxEventStream, ModelError> {
    let raw = http_transport::collect_bytes(bytes).await?;
    let mut resp: ResponseSnapshot = serde_json::from_slice(&raw)
        .map_err(|e| error::protocol(format!("bad responses json: {e}")))?;
    if resp.status.as_deref() == Some("failed") || resp.error.is_some() {
        let msg = resp.error.and_then(|e| e.message).unwrap_or_default();
        return Err(error::protocol(format!("openai responses error: {msg}")));
    }
    let mut parser = Parser {
        usage: None,
        stop: StopReason::Stop,
        called_tool: false,
        reasoning_streamed: false,
        tools: Vec::new(),
        searches: SearchTracker::default(),
    };
    let mut events = Vec::new();
    for (idx, item) in mem::take(&mut resp.output).into_iter().enumerate() {
        match item.kind.as_str() {
            "reasoning" => {
                events.push(StreamEvent::ThinkingStart);
                events.extend(parser.item_done(Some(idx), item));
            }
            "web_search_call" | "function_call" => {
                events.extend(parser.item_done(Some(idx), item));
            }
            "message" => {
                let mut text = String::new();
                for part in item.content {
                    if let Some(chunk) = part.text.or(part.refusal).filter(|s| !s.is_empty()) {
                        text.push_str(&chunk);
                    }
                    for ann in part.annotations {
                        parser.searches.add_annotation(ann);
                    }
                }
                if !text.is_empty() {
                    events.push(StreamEvent::TextStart);
                    events.push(StreamEvent::TextDelta { delta: text });
                    events.push(StreamEvent::TextEnd);
                }
            }
            _ => {}
        }
    }
    let finish_kind = match resp.status.as_deref() {
        Some("incomplete") => "response.incomplete",
        _ => "response.completed",
    };
    events.extend(parser.finish_response(finish_kind, Some(resp)));
    Ok(Box::pin(stream::iter(events.into_iter().map(Ok))))
}
