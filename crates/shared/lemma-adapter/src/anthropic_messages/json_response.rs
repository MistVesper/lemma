use futures::stream;
use serde_json::Value;

use lemma_core::{StopReason, StreamEvent, ThinkingReplay, ToolCall, Usage};
use lemma_model::{BoxEventStream, ModelError};

use crate::error;
use crate::http_transport::{self, ByteStream};

use super::event::{self, ContentBlockStart, MessageResponse};
use super::web_search::ServerSearches;

pub(super) async fn parse(bytes: ByteStream) -> Result<BoxEventStream, ModelError> {
    let raw = http_transport::collect_bytes(bytes).await?;
    let resp: MessageResponse = serde_json::from_slice(&raw)
        .map_err(|e| error::protocol(format!("bad anthropic json: {e}")))?;
    if resp.kind == "error" || resp.error.is_some() {
        let msg = resp.error.map_or_default(|e| e.message);
        return Err(error::protocol(format!("anthropic error: {msg}")));
    }
    let mut events = Vec::new();
    let mut searches = ServerSearches::default();
    let mut called_tool = false;
    for block in resp.content {
        emit_block(block, &mut searches, &mut called_tool, &mut events);
    }
    searches.flush(&mut events);
    let stop_reason = match resp.stop_reason.as_deref() {
        Some(reason) => event::map_stop_reason(reason),
        None if called_tool => StopReason::ToolUse,
        None => StopReason::Stop,
    };
    let usage = resp.usage.and_then(|u| {
        if u.input_tokens.is_none() && u.output_tokens.is_none() {
            None
        } else {
            Some(Usage {
                input: u.input_tokens.unwrap_or(0),
                output: u.output_tokens.unwrap_or(0),
            })
        }
    });
    events.push(StreamEvent::Done { stop_reason, usage });
    Ok(Box::pin(stream::iter(events.into_iter().map(Ok))))
}

fn emit_block(
    block: ContentBlockStart,
    searches: &mut ServerSearches,
    called_tool: &mut bool,
    events: &mut Vec<StreamEvent>,
) {
    match block.kind.as_str() {
        "thinking" => {
            events.push(StreamEvent::ThinkingStart);
            if let Some(delta) = block.thinking.filter(|t| !t.is_empty()) {
                events.push(StreamEvent::ThinkingDelta { delta });
            }
            let replay = block
                .signature
                .filter(|s| !s.is_empty())
                .map(|signature| ThinkingReplay::Anthropic { signature });
            events.push(StreamEvent::ThinkingEnd { replay });
        }
        "redacted_thinking" => {
            if let Some(data) = block.data.filter(|d| !d.is_empty()) {
                events.push(StreamEvent::ThinkingStart);
                events.push(StreamEvent::ThinkingEnd {
                    replay: Some(ThinkingReplay::AnthropicRedacted { data }),
                });
            }
        }
        "server_tool_use" => {
            let name = block.name.unwrap_or_default();
            if event::is_web_search_server_tool(&name) {
                let id = block.id.unwrap_or_default();
                let (query, event) = ServerSearches::start(id.clone(), block.input.as_ref());
                searches.record_snapshot(id, query);
                events.push(event);
            }
        }
        "web_search_tool_result" => {
            let id = block.tool_use_id.unwrap_or_default();
            events.push(searches.finish(id, block.content.as_ref()));
        }
        "text" => {
            if let Some(delta) = block.text.filter(|t| !t.is_empty()) {
                events.push(StreamEvent::TextStart);
                events.push(StreamEvent::TextDelta { delta });
                events.push(StreamEvent::TextEnd);
            }
        }
        "tool_use" => {
            *called_tool = true;
            let id = block.id.unwrap_or_default();
            let name = block.name.unwrap_or_default();
            let arguments = block
                .input
                .unwrap_or_else(|| Value::Object(Default::default()));
            let raw_args = serde_json::to_string(&arguments).unwrap_or_default();
            events.push(StreamEvent::ToolCallStart {
                id: id.clone(),
                name: name.clone(),
            });
            if !raw_args.is_empty() {
                events.push(StreamEvent::ToolCallDelta { delta: raw_args });
            }
            events.push(StreamEvent::ToolCallEnd {
                call: ToolCall {
                    id,
                    name,
                    arguments,
                    replay: None,
                },
            });
        }
        _ => {}
    }
}
