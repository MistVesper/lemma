use lemma_core::{ApiFormat, ModelError, StopReason, StreamEvent, ThinkingReplay, Usage};

use crate::adapter::error;
use crate::adapter::sse::SseParser;

use super::event::{Event, OutputItem, RawAnnotation, ResponseSnapshot};
use super::tool_slots::ToolSlots;
use super::web_search::SearchTracker;

pub(super) struct Parser {
    usage: Option<Usage>,
    stop: StopReason,
    reasoning_streamed: bool,
    tools: ToolSlots,
    searches: SearchTracker,
    saw_event: bool,
    saw_terminal: bool,
}

impl Default for Parser {
    fn default() -> Self {
        Self {
            usage: None,
            stop: StopReason::Stop,
            reasoning_streamed: false,
            tools: ToolSlots::default(),
            searches: SearchTracker::default(),
            saw_event: false,
            saw_terminal: false,
        }
    }
}

impl Parser {
    pub(super) fn add_annotation(&mut self, annotation: RawAnnotation) {
        self.searches.add_annotation(annotation);
    }

    fn item_added(
        &mut self,
        output_index: Option<u32>,
        item: OutputItem,
    ) -> Result<Vec<StreamEvent>, ModelError> {
        match item.kind.as_str() {
            "reasoning" => {
                self.reasoning_streamed = false;
                Ok(vec![StreamEvent::ThinkingStart])
            }
            "web_search_call" => Ok(self.searches.item_added(output_index, item)),
            "function_call" => self.tools.item_added(output_index, item),
            _ => Ok(Vec::new()),
        }
    }

    pub(super) fn item_done(
        &mut self,
        output_index: Option<u32>,
        item: OutputItem,
    ) -> Result<Vec<StreamEvent>, ModelError> {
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
                Ok(out)
            }
            "web_search_call" => Ok(self.searches.item_done(output_index, item)),
            "function_call" => self.tools.item_done(output_index, item),
            _ => Ok(Vec::new()),
        }
    }

    pub(super) fn finish_response(
        &mut self,
        kind: &str,
        snapshot: Option<ResponseSnapshot>,
    ) -> Vec<StreamEvent> {
        let mut incomplete_max_tokens = kind == "response.incomplete";
        let mut content_filtered = false;
        if let Some(resp) = snapshot {
            for item in resp.output.into_iter().flatten() {
                for part in item.content {
                    for ann in part.annotations {
                        self.searches.add_annotation(ann);
                    }
                }
            }
            if let Some(u) = resp.usage {
                self.usage = Some(Usage {
                    input: u.input_tokens.unwrap_or(0),
                    output: u.output_tokens.unwrap_or(0),
                });
            }
            if incomplete_max_tokens || resp.status.as_deref() == Some("incomplete") {
                let reason = resp.incomplete_details.and_then(|d| d.reason);
                incomplete_max_tokens = reason.as_deref().is_none_or(|r| r == "max_output_tokens");
                content_filtered = reason.as_deref() == Some("content_filter");
            }
        }
        let mut out = Vec::new();
        self.tools.end_pending(&mut out);
        self.searches.flush(&mut out);
        self.stop = if self.tools.called_tool {
            StopReason::ToolUse
        } else if content_filtered {
            StopReason::ContentFilter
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
        let event: Event = serde_json::from_str(data)
            .map_err(|e| error::endpoint_mismatch(format!("bad event: {e}")))?;
        self.saw_event = true;
        match event.kind.as_str() {
            "response.output_item.added" => match event.item {
                Some(item) => self.item_added(event.output_index, item),
                None => Ok(Vec::new()),
            },
            "response.output_item.done" => match event.item {
                Some(item) => self.item_done(event.output_index, item),
                None => Ok(Vec::new()),
            },
            "response.output_text.delta" => Ok(event
                .delta
                .filter(|d| !d.is_empty())
                .into_iter()
                .map(|delta| StreamEvent::TextDelta { delta })
                .collect()),
            "response.output_text.annotation.added" => {
                if let Some(ann) = event.annotation {
                    self.searches.add_annotation(ann);
                }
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
            "response.function_call_arguments.delta" => match event.delta.filter(|d| !d.is_empty())
            {
                Some(fragment) => {
                    self.tools
                        .delta(event.output_index, event.item_id.as_deref(), fragment)
                }
                None => Ok(Vec::new()),
            },
            "response.completed" | "response.incomplete" => {
                self.saw_terminal = true;
                Ok(self.finish_response(&event.kind, event.response))
            }
            "response.failed" | "error" => {
                Err(error::classify(ApiFormat::OpenAiResponses, None, data))
            }
            _ => Ok(Vec::new()),
        }
    }

    fn on_eof(&mut self) -> Option<Usage> {
        self.usage.take()
    }

    fn on_stop_reason(&self) -> StopReason {
        if self.tools.called_tool {
            StopReason::ToolUse
        } else {
            self.stop
        }
    }

    fn flush(&mut self) -> Vec<StreamEvent> {
        let mut events = Vec::new();
        self.tools.end_pending(&mut events);
        self.searches.flush(&mut events);
        events
    }

    fn saw_event(&self) -> bool {
        self.saw_event
    }

    fn saw_terminal(&self) -> bool {
        self.saw_terminal
    }

    fn terminal_event(&self) -> &'static str {
        "response.completed"
    }
}
