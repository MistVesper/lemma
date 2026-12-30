use lemma_core::ApiFormat;
use lemma_http::ByteStream;

use crate::event_stream::BoxEventStream;
use crate::model_error::ModelError;
use crate::stream_event::StreamEvent;
use crate::{error, sse};

use super::event::ResponseSnapshot;
use super::parser::Parser;

pub(super) async fn parse_json(bytes: ByteStream) -> Result<BoxEventStream, ModelError> {
    let raw = lemma_http::collect_bytes(bytes).await?;
    let mut resp: ResponseSnapshot = serde_json::from_slice(&raw)
        .map_err(|e| error::endpoint_mismatch(format!("bad responses json: {e}")))?;
    if resp.status.as_deref() == Some("failed") || resp.error.is_some() {
        return Err(error::classify_bytes(ApiFormat::OpenAiResponses, &raw));
    }
    let output = resp
        .output
        .take()
        .ok_or_else(|| error::endpoint_mismatch("bad responses json: missing output".to_owned()))?;
    let mut parser = Parser::default();
    let mut events = Vec::new();
    for (idx, item) in output.into_iter().enumerate() {
        let idx_u32 = u32::try_from(idx).ok();
        match item.kind.as_str() {
            "reasoning" => {
                events.push(StreamEvent::ThinkingStart);
                events.extend(parser.item_done(idx_u32, item)?);
            }
            "web_search_call" | "function_call" => {
                events.extend(parser.item_done(idx_u32, item)?);
            }
            "message" => {
                let mut text = String::new();
                for part in item.content {
                    if let Some(chunk) = part.text.or(part.refusal).filter(|s| !s.is_empty()) {
                        text.push_str(&chunk);
                    }
                    for ann in part.annotations {
                        parser.add_annotation(ann);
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
    events.extend(parser.finish_response(finish_kind, Some(resp))?);
    Ok(sse::stream_events(events))
}
