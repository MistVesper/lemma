use futures::stream;

use lemma_core::{StopReason, StreamEvent, ThinkingReplay, ToolCall, ToolCallReplay, Usage};
use lemma_model::{BoxEventStream, ModelError};

use crate::error;
use crate::http_transport::{self, ByteStream};

use super::chunk::{self, Chunk, Part};
use super::grounding::GroundingCollector;

pub(super) async fn parse(bytes: ByteStream) -> Result<BoxEventStream, ModelError> {
    let raw = http_transport::collect_bytes(bytes).await?;
    let trimmed = raw
        .iter()
        .copied()
        .find(|b| !b.is_ascii_whitespace())
        .unwrap_or_default();
    let chunks: Vec<Chunk> = if trimmed == b'[' {
        serde_json::from_slice(&raw)
            .map_err(|e| error::protocol(format!("bad gemini json: {e}")))?
    } else {
        let single: Chunk = serde_json::from_slice(&raw)
            .map_err(|e| error::protocol(format!("bad gemini json: {e}")))?;
        vec![single]
    };
    let mut events = Vec::new();
    let mut grounding = GroundingCollector::default();
    let mut usage: Option<Usage> = None;
    let mut finish_reason: Option<String> = None;
    let mut called_tool = false;
    let mut next_call = 0_u64;
    for chunk in chunks {
        if let Some(err) = chunk.error {
            return Err(error::protocol(format!("gemini error: {}", err.message)));
        }
        if let Some(u) = chunk.usage {
            usage = Some(u.into());
        }
        if let Some(cand) = chunk.candidates.into_iter().next() {
            if let Some(reason) = cand.finish_reason {
                finish_reason = Some(reason);
            }
            if let Some(meta) = cand.grounding {
                grounding.record_grounding(meta);
            }
            if let Some(url_ctx) = cand.url_context {
                grounding.record_url_context(url_ctx);
            }
            if let Some(content) = cand.content {
                for part in content.parts {
                    emit_part(
                        part,
                        &mut grounding,
                        &mut called_tool,
                        &mut next_call,
                        &mut events,
                    );
                }
            }
        }
    }
    grounding.flush(&mut events);
    let stop_reason = if called_tool {
        StopReason::ToolUse
    } else {
        finish_reason
            .as_deref()
            .map_or(StopReason::Stop, chunk::map_finish_reason)
    };
    events.push(StreamEvent::Done { stop_reason, usage });
    Ok(Box::pin(stream::iter(events.into_iter().map(Ok))))
}

fn emit_part(
    part: Part,
    grounding: &mut GroundingCollector,
    called_tool: &mut bool,
    next_call: &mut u64,
    events: &mut Vec<StreamEvent>,
) {
    if let Some(server_call) = part.tool_call {
        grounding.record_server_call(server_call);
        return;
    }
    if part.thought {
        let delta = part.text.filter(|t| !t.is_empty());
        let replay = part
            .thought_signature
            .filter(|s| !s.is_empty())
            .map(|thought_signature| ThinkingReplay::Gemini { thought_signature });
        if delta.is_some() || replay.is_some() {
            events.push(StreamEvent::ThinkingStart);
            if let Some(delta) = delta {
                events.push(StreamEvent::ThinkingDelta { delta });
            }
            events.push(StreamEvent::ThinkingEnd { replay });
        }
        return;
    }
    if let Some(call) = part.function_call {
        *called_tool = true;
        let id = call.id.filter(|s| !s.is_empty()).unwrap_or_else(|| {
            let id = format!("call_{next_call}");
            *next_call += 1;
            id
        });
        let replay = part
            .thought_signature
            .filter(|s| !s.is_empty())
            .map(|thought_signature| ToolCallReplay::Gemini { thought_signature });
        let raw_args = serde_json::to_string(&call.args).unwrap_or_default();
        events.push(StreamEvent::ToolCallStart {
            id: id.clone(),
            name: call.name.clone(),
        });
        if !raw_args.is_empty() {
            events.push(StreamEvent::ToolCallDelta { delta: raw_args });
        }
        events.push(StreamEvent::ToolCallEnd {
            call: ToolCall {
                id,
                name: call.name,
                arguments: call.args,
                replay,
            },
        });
        return;
    }
    if let Some(delta) = part.text.filter(|t| !t.is_empty()) {
        events.push(StreamEvent::TextStart);
        events.push(StreamEvent::TextDelta { delta });
        events.push(StreamEvent::TextEnd);
    }
}
