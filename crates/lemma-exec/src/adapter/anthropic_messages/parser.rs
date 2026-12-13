use std::mem;

use lemma_core::ModelError;
use lemma_core::{StopReason, StreamEvent, ThinkingReplay, ToolCall, Usage};

use crate::adapter::error;
use crate::adapter::sse::SseParser;

use super::event::{self, ContentBlockStart, Delta, Event, RawUsage};
use super::web_search::ServerSearches;

pub(super) struct Parser {
    pub(super) input: Option<i64>,
    pub(super) output: Option<i64>,
    pub(super) stop: StopReason,
    pub(super) block: Block,
    pub(super) searches: ServerSearches,
}

pub(super) enum Block {
    None,
    Text,
    Thinking {
        signature: String,
    },
    RedactedThinking {
        data: String,
    },
    Tool {
        id: String,
        name: String,
        args: String,
    },
    ServerSearch {
        id: String,
        query: String,
        args: String,
    },
}

impl Parser {
    fn usage(&self) -> Option<Usage> {
        if self.input.is_none() && self.output.is_none() {
            return None;
        }
        Some(Usage {
            input: self.input.unwrap_or(0),
            output: self.output.unwrap_or(0),
        })
    }

    fn merge(&mut self, u: &RawUsage) {
        if let Some(i) = u.input_tokens {
            self.input = Some(i);
        }
        if let Some(o) = u.output_tokens {
            self.output = Some(o);
        }
    }

    fn block_start(&mut self, block: ContentBlockStart) -> Vec<StreamEvent> {
        match block.kind.as_str() {
            "text" => {
                self.block = Block::Text;
                vec![StreamEvent::TextStart]
            }
            "thinking" => {
                self.block = Block::Thinking {
                    signature: String::new(),
                };
                vec![StreamEvent::ThinkingStart]
            }
            "redacted_thinking" => {
                if let Some(data) = block.data.filter(|d| !d.is_empty()) {
                    self.block = Block::RedactedThinking { data };
                    vec![StreamEvent::ThinkingStart]
                } else {
                    Vec::new()
                }
            }
            "tool_use" => {
                let id = block.id.unwrap_or_default();
                let name = block.name.unwrap_or_default();
                self.block = Block::Tool {
                    id: id.clone(),
                    name: name.clone(),
                    args: String::new(),
                };
                vec![StreamEvent::ToolCallStart { id, name }]
            }
            "server_tool_use" => {
                let name = block.name.unwrap_or_default();
                if !event::is_web_search_server_tool(&name) {
                    self.block = Block::None;
                    return Vec::new();
                }
                let id = block.id.unwrap_or_default();
                let (query, event) = ServerSearches::start(id.clone(), block.input.as_ref());
                self.block = Block::ServerSearch {
                    id,
                    query,
                    args: String::new(),
                };
                vec![event]
            }
            "web_search_tool_result" => {
                self.block = Block::None;
                let id = block.tool_use_id.unwrap_or_default();
                vec![self.searches.finish(id, block.content.as_ref())]
            }
            _ => Vec::new(),
        }
    }

    fn block_delta(&mut self, delta: Delta) -> Vec<StreamEvent> {
        match delta.kind.as_deref() {
            Some("text_delta") => delta
                .text
                .filter(|t| !t.is_empty())
                .into_iter()
                .map(|delta| StreamEvent::TextDelta { delta })
                .collect(),
            Some("thinking_delta") => delta
                .thinking
                .filter(|t| !t.is_empty())
                .into_iter()
                .map(|delta| StreamEvent::ThinkingDelta { delta })
                .collect(),
            Some("signature_delta") => {
                if let (Block::Thinking { signature }, Some(part)) =
                    (&mut self.block, delta.signature)
                {
                    signature.push_str(&part);
                }
                Vec::new()
            }
            Some("input_json_delta") => {
                let Some(fragment) = delta.partial_json.filter(|t| !t.is_empty()) else {
                    return Vec::new();
                };
                match &mut self.block {
                    Block::Tool { args, .. } => {
                        args.push_str(&fragment);
                        vec![StreamEvent::ToolCallDelta { delta: fragment }]
                    }
                    Block::ServerSearch { args, .. } => {
                        args.push_str(&fragment);
                        Vec::new()
                    }
                    _ => Vec::new(),
                }
            }
            _ => Vec::new(),
        }
    }

    fn block_stop(&mut self) -> Vec<StreamEvent> {
        let block = mem::replace(&mut self.block, Block::None);
        match block {
            Block::Text => vec![StreamEvent::TextEnd],
            Block::Thinking { signature } => {
                let replay =
                    (!signature.is_empty()).then_some(ThinkingReplay::Anthropic { signature });
                vec![StreamEvent::ThinkingEnd { replay }]
            }
            Block::RedactedThinking { data } => {
                let replay =
                    (!data.is_empty()).then_some(ThinkingReplay::AnthropicRedacted { data });
                vec![StreamEvent::ThinkingEnd { replay }]
            }
            Block::Tool { id, name, args } => {
                let arguments =
                    serde_json::from_str(&args).unwrap_or(serde_json::Value::String(args));
                vec![StreamEvent::ToolCallEnd {
                    call: ToolCall {
                        id,
                        name,
                        arguments,
                        replay: None,
                    },
                }]
            }
            Block::ServerSearch { id, query, args } => {
                self.searches.record_stop(id, query, &args);
                Vec::new()
            }
            Block::None => Vec::new(),
        }
    }
}

impl SseParser for Parser {
    fn parse_line(&mut self, data: &str) -> Result<Vec<StreamEvent>, ModelError> {
        let event: Event =
            serde_json::from_str(data).map_err(|e| error::protocol(format!("bad event: {e}")))?;
        match event.kind.as_str() {
            "content_block_start" => Ok(match event.content_block {
                Some(block) => self.block_start(block),
                None => Vec::new(),
            }),
            "content_block_delta" => Ok(match event.delta {
                Some(delta) => self.block_delta(delta),
                None => Vec::new(),
            }),
            "content_block_stop" => Ok(self.block_stop()),
            "message_start" => {
                if let Some(u) = event.message.and_then(|m| m.usage) {
                    self.merge(&u);
                }
                Ok(Vec::new())
            }
            "message_delta" => {
                if let Some(reason) = event.delta.as_ref().and_then(|d| d.stop_reason.as_deref()) {
                    self.stop = event::map_stop_reason(reason);
                }
                if let Some(u) = event.usage {
                    self.merge(&u);
                }
                Ok(Vec::new())
            }
            "message_stop" => {
                let mut out = self.block_stop();
                self.searches.flush(&mut out);
                out.push(StreamEvent::Done {
                    stop_reason: self.stop,
                    usage: self.usage(),
                });
                Ok(out)
            }
            "error" => Err(error::protocol(format!(
                "anthropic error: {}",
                event.error.map_or_default(|e| e.message)
            ))),
            _ => Ok(Vec::new()),
        }
    }

    fn on_eof(&mut self) -> Option<Usage> {
        self.usage()
    }

    fn flush(&mut self) -> Vec<StreamEvent> {
        let mut out = self.block_stop();
        self.searches.flush(&mut out);
        out
    }
}
