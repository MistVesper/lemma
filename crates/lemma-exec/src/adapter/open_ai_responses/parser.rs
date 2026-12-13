use lemma_core::ModelError;
use lemma_core::{StopReason, StreamEvent, ThinkingReplay, ToolCall, ToolCallReplay, Usage};

use crate::adapter::error;
use crate::adapter::sse::SseParser;

use super::event::{Event, OutputItem, ResponseSnapshot};
use super::web_search::SearchTracker;

pub(super) struct Parser {
    pub(super) usage: Option<Usage>,
    pub(super) stop: StopReason,
    pub(super) called_tool: bool,
    pub(super) reasoning_streamed: bool,
    pub(super) tools: Vec<ToolAcc>,
    pub(super) searches: SearchTracker,
}

#[derive(Default)]
pub(super) struct ToolAcc {
    item_id: String,
    call_id: String,
    name: String,
    args: String,
    started: bool,
    ended: bool,
}

impl ToolAcc {
    fn update(&mut self, id: Option<String>, call_id: Option<String>, name: Option<String>) {
        if let Some(id) = id.filter(|s| !s.is_empty()) {
            self.item_id = id;
        }
        if let Some(call_id) = call_id.filter(|s| !s.is_empty()) {
            self.call_id = call_id;
        }
        if let Some(name) = name.filter(|s| !s.is_empty()) {
            self.name = name;
        }
    }
}

impl Parser {
    fn tool_slot(&mut self, output_index: Option<usize>, item_id: Option<&str>) -> usize {
        if let Some(index) = output_index {
            if self.tools.len() <= index {
                self.tools.resize_with(index + 1, ToolAcc::default);
            }
            return index;
        }
        if let Some(id) = item_id.filter(|s| !s.is_empty())
            && let Some(pos) = self.tools.iter().position(|acc| acc.item_id == id)
        {
            return pos;
        }
        self.tools.push(ToolAcc::default());
        self.tools.len() - 1
    }

    fn end_tool(acc: &mut ToolAcc, final_args: Option<String>) -> StreamEvent {
        acc.ended = true;
        let raw = final_args
            .filter(|a| !a.is_empty())
            .unwrap_or_else(|| acc.args.clone());
        let arguments = serde_json::from_str(&raw).unwrap_or(serde_json::Value::String(raw));
        let replay = (!acc.item_id.is_empty()).then_some(ToolCallReplay::OpenAiResponses {
            item_id: acc.item_id.clone(),
        });
        StreamEvent::ToolCallEnd {
            call: ToolCall {
                id: acc.call_id.clone(),
                name: acc.name.clone(),
                arguments,
                replay,
            },
        }
    }

    fn end_pending_tools(&mut self, events: &mut Vec<StreamEvent>) {
        for acc in &mut self.tools {
            if acc.started && !acc.ended {
                events.push(Self::end_tool(acc, None));
            }
        }
    }

    pub(super) fn item_added(
        &mut self,
        output_index: Option<usize>,
        item: OutputItem,
    ) -> Vec<StreamEvent> {
        match item.kind.as_str() {
            "reasoning" => {
                self.reasoning_streamed = false;
                vec![StreamEvent::ThinkingStart]
            }
            "web_search_call" => self.searches.item_added(output_index, item),
            "function_call" => {
                let slot = self.tool_slot(output_index, item.id.as_deref());
                let acc = &mut self.tools[slot];
                acc.update(item.id, item.call_id, item.name);
                let mut out = Vec::new();
                if !acc.started && !acc.call_id.is_empty() && !acc.name.is_empty() {
                    acc.started = true;
                    self.called_tool = true;
                    out.push(StreamEvent::ToolCallStart {
                        id: acc.call_id.clone(),
                        name: acc.name.clone(),
                    });
                }
                if let Some(fragment) = item.arguments.filter(|a| !a.is_empty()) {
                    acc.args.push_str(&fragment);
                    if acc.started {
                        out.push(StreamEvent::ToolCallDelta { delta: fragment });
                    }
                }
                out
            }
            _ => Vec::new(),
        }
    }

    pub(super) fn item_done(
        &mut self,
        output_index: Option<usize>,
        item: OutputItem,
    ) -> Vec<StreamEvent> {
        match item.kind.as_str() {
            "reasoning" => {
                let mut out = Vec::new();
                if !self.reasoning_streamed {
                    let summary: String = item.summary.into_iter().filter_map(|p| p.text).collect();
                    if !summary.is_empty() {
                        out.push(StreamEvent::ThinkingDelta { delta: summary });
                    }
                }
                self.reasoning_streamed = false;
                let id = item.id.unwrap_or_default();
                let replay = (!id.is_empty() || item.encrypted_content.is_some()).then_some(
                    ThinkingReplay::OpenAiResponses {
                        id,
                        encrypted_content: item.encrypted_content,
                    },
                );
                out.push(StreamEvent::ThinkingEnd { replay });
                out
            }
            "web_search_call" => self.searches.item_done(output_index, item),
            "function_call" => {
                let slot = self.tool_slot(output_index, item.id.as_deref());
                let acc = &mut self.tools[slot];
                acc.update(item.id, item.call_id, item.name);
                let mut out = Vec::new();
                if !acc.started && !acc.call_id.is_empty() && !acc.name.is_empty() {
                    acc.started = true;
                    out.push(StreamEvent::ToolCallStart {
                        id: acc.call_id.clone(),
                        name: acc.name.clone(),
                    });
                    if let Some(args) = item.arguments.as_ref().filter(|a| !a.is_empty()) {
                        out.push(StreamEvent::ToolCallDelta {
                            delta: args.clone(),
                        });
                    }
                }
                if !acc.ended && !acc.call_id.is_empty() && !acc.name.is_empty() {
                    self.called_tool = true;
                    out.push(Self::end_tool(acc, item.arguments));
                }
                out
            }
            _ => Vec::new(),
        }
    }

    pub(super) fn finish_response(
        &mut self,
        kind: &str,
        snapshot: Option<ResponseSnapshot>,
    ) -> Vec<StreamEvent> {
        let mut incomplete_max_tokens = kind == "response.incomplete";
        if let Some(resp) = snapshot {
            resp.output
                .into_iter()
                .flat_map(|i| i.content)
                .flat_map(|p| p.annotations)
                .for_each(|a| self.searches.add_annotation(a));
            if let Some(u) = resp.usage {
                self.usage = Some(Usage {
                    input: u.input_tokens.unwrap_or(0),
                    output: u.output_tokens.unwrap_or(0),
                });
            }
            if incomplete_max_tokens || resp.status.as_deref() == Some("incomplete") {
                let reason = resp.incomplete_details.and_then(|d| d.reason);
                incomplete_max_tokens = reason.as_deref().is_none_or(|r| r == "max_output_tokens");
            }
        }
        let mut out = Vec::new();
        self.end_pending_tools(&mut out);
        self.searches.flush(&mut out);
        self.stop = if self.called_tool {
            StopReason::ToolUse
        } else if incomplete_max_tokens {
            StopReason::Length
        } else {
            StopReason::Stop
        };
        out.push(StreamEvent::Done {
            stop_reason: self.stop,
            usage: self.usage.take(),
        });
        out
    }
}

impl SseParser for Parser {
    fn parse_line(&mut self, data: &str) -> Result<Vec<StreamEvent>, ModelError> {
        if data == "[DONE]" {
            return Ok(Vec::new());
        }
        let event: Event =
            serde_json::from_str(data).map_err(|e| error::protocol(format!("bad event: {e}")))?;
        match event.kind.as_str() {
            "response.output_item.added" => Ok(event
                .item
                .map_or_else(Vec::new, |i| self.item_added(event.output_index, i))),
            "response.output_item.done" => Ok(event
                .item
                .map_or_else(Vec::new, |i| self.item_done(event.output_index, i))),
            "response.output_text.delta" => Ok(event
                .delta
                .filter(|d| !d.is_empty())
                .into_iter()
                .map(|delta| StreamEvent::TextDelta { delta })
                .collect()),
            "response.output_text.annotation.added" => {
                event
                    .annotation
                    .into_iter()
                    .for_each(|a| self.searches.add_annotation(a));
                Ok(Vec::new())
            }
            "response.reasoning_summary_text.delta" | "response.reasoning_text.delta" => Ok(event
                .delta
                .filter(|d| !d.is_empty())
                .into_iter()
                .map(|delta| {
                    self.reasoning_streamed = true;
                    StreamEvent::ThinkingDelta { delta }
                })
                .collect()),
            "response.function_call_arguments.delta" => {
                let Some(fragment) = event.delta.filter(|d| !d.is_empty()) else {
                    return Ok(Vec::new());
                };
                let slot = self.tool_slot(event.output_index, event.item_id.as_deref());
                let acc = &mut self.tools[slot];
                acc.args.push_str(&fragment);
                Ok(acc
                    .started
                    .then_some(StreamEvent::ToolCallDelta { delta: fragment })
                    .into_iter()
                    .collect())
            }
            "response.completed" | "response.incomplete" => {
                Ok(self.finish_response(&event.kind, event.response))
            }
            "response.failed" | "error" => {
                let msg = event
                    .error
                    .and_then(|e| e.message)
                    .or_else(|| event.response.and_then(|r| r.error).and_then(|e| e.message))
                    .or(event.message)
                    .unwrap_or_default();
                Err(error::protocol(format!("openai responses error: {msg}")))
            }
            _ => Ok(Vec::new()),
        }
    }

    fn on_eof(&mut self) -> Option<Usage> {
        self.usage.take()
    }

    fn on_stop_reason(&self) -> StopReason {
        if self.called_tool {
            StopReason::ToolUse
        } else {
            self.stop
        }
    }

    fn flush(&mut self) -> Vec<StreamEvent> {
        let mut events = Vec::new();
        self.end_pending_tools(&mut events);
        self.searches.flush(&mut events);
        events
    }
}
