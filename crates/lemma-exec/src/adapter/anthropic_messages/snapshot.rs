use lemma_core::{
    ApiFormat, BoxEventStream, ModelError, StopReason, StreamEvent, ThinkingReplay, ToolCall, Usage,
};
use serde_json::Value;

use crate::adapter::error;
use crate::adapter::http_transport::{self, ByteStream};
use crate::adapter::request;
use crate::adapter::sse;

use super::event::{self, ContentBlockStart, MessageResponse};
use super::web_search::ServerSearches;

pub(super) async fn parse_json(bytes: ByteStream) -> Result<BoxEventStream, ModelError> {
    let raw = http_transport::collect_bytes(bytes).await?;
    let resp: MessageResponse = serde_json::from_slice(&raw)
        .map_err(|e| error::endpoint_mismatch(format!("bad anthropic json: {e}")))?;
    if resp.kind == "error" || resp.error.is_some() {
        return Err(error::classify_bytes(ApiFormat::AnthropicMessages, &raw));
    }
    let content = resp.content.ok_or_else(|| {
        error::endpoint_mismatch("bad anthropic json: missing content".to_owned())
    })?;
    let mut events = Vec::new();
    let mut searches = ServerSearches::default();
    let mut called_tool = false;
    for block in content {
        emit_snapshot_block(block, &mut searches, &mut called_tool, &mut events);
    }
    searches.flush(&mut events);
    let stop_reason = match resp.stop_reason.as_deref() {
        Some(reason) => event::map_stop_reason(reason),
        None if called_tool => StopReason::ToolUse,
        None => StopReason::Stop,
    };
    let usage = resp.usage.and_then(|u| {
        let input = u.input();
        (input.is_some() || u.output_tokens.is_some()).then(|| Usage {
            input: input.unwrap_or(0),
            output: u.output_tokens.unwrap_or(0),
        })
    });
    events.push(StreamEvent::Done { stop_reason, usage });
    Ok(sse::stream_events(events))
}

fn emit_snapshot_block(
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
            let call = ToolCall::from_value(
                id.clone(),
                name.clone(),
                block.input.unwrap_or(Value::Null),
                None,
            );
            let raw_args = request::stringify_args(&call.arguments);
            events.push(StreamEvent::ToolCallStart { id, name });
            events.push(StreamEvent::ToolCallDelta { delta: raw_args });
            events.push(StreamEvent::ToolCallEnd { call });
        }
        _ => {}
    }
}
