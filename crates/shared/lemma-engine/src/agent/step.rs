use std::mem;

use chrono::{DateTime, Utc};
use serde_json::Value;

use crate::agent::TurnEvent;
use crate::model;
use crate::model::{
    Adapter, ContentBlock, Message, ModelError, ModelRequest, StopReason, StreamEvent, TextContent, ThinkingContent,
    ToolCall, Usage,
};
use crate::session::{MessageStatus, MessageUpdate};
use crate::tool::CancelToken;

/// One model call: the blocks its stream produced and how the stream ended.
#[derive(Default)]
pub(crate) struct Step {
    pub(crate) blocks: Vec<ContentBlock>,
    pub(crate) stop_reason: StopReason,
    pub(crate) usage: Option<Usage>,
    /// Message of the failure that broke the stream off.
    pub(crate) error: Option<String>,
    pub(crate) aborted: bool,
    pub(crate) ended_at: DateTime<Utc>,
    /// Whether the last block still takes deltas.
    open: bool,
    /// Raw argument JSON of the open tool call.
    arguments: String,
}

impl Step {
    /// Streams `request` until the stream ends, fails, or `cancel` fires, reporting deltas to `observer`.
    pub(crate) async fn run<A: Adapter, O: Fn(TurnEvent)>(
        adapter: &A,
        request: ModelRequest,
        observer: &O,
        cancel: &CancelToken,
    ) -> Self {
        use futures::StreamExt;

        let mut step = Self::default();
        let streamed = async {
            let mut events = adapter.stream(request).await?;
            while let Some(event) = events.next().await {
                if let Some(delta) = step.apply(event?) {
                    observer(delta);
                }
            }
            Ok::<_, ModelError>(())
        };
        let ended = tokio::select! {
            result = streamed => Some(result),
            () = cancel.cancelled() => None,
        };
        step.seal(None);
        step.ended_at = Utc::now();
        match ended {
            Some(Ok(())) => {}
            Some(Err(error)) => step.error = Some(error.message),
            None => {
                step.aborted = true;
                step.stop_reason = StopReason::Aborted;
            }
        }
        step
    }

    /// Stamps `at` as the end of every thinking block that started and has no end yet.
    pub(crate) fn finish_thinking(&mut self, at: DateTime<Utc>) {
        for block in &mut self.blocks {
            if let ContentBlock::Thinking(thinking) = block
                && thinking.started_at.is_some()
            {
                thinking.finished_at.get_or_insert(at);
            }
        }
    }

    /// The settled assistant message; a text-only answer is stored as one text block.
    pub(crate) fn update(&self) -> MessageUpdate {
        let content = if self.blocks.iter().all(|block| matches!(block, ContentBlock::Text(_))) {
            vec![ContentBlock::Text(TextContent { text: model::text_of(&self.blocks) })]
        } else {
            self.blocks.clone()
        };
        let status = if self.aborted {
            MessageStatus::Aborted
        } else if self.error.is_some() {
            MessageStatus::Error
        } else {
            MessageStatus::Done
        };
        let body = Message::Assistant { content, stop_reason: self.stop_reason, usage: self.usage };
        MessageUpdate { body, status, error: self.error.clone() }
    }

    /// Folds `event` into the blocks; a delta without its start opens a new block, and the first text
    /// after thinking ends the latest started thinking block.
    fn apply(&mut self, event: StreamEvent) -> Option<TurnEvent> {
        let at = Utc::now();
        match event {
            StreamEvent::TextStart => self.open(ContentBlock::Text(TextContent { text: String::new() })),
            StreamEvent::ThinkingStart => self.open(thinking(String::new(), None)),
            StreamEvent::ToolCallStart { id, name } => {
                let call = ToolCall { id, name, arguments: Value::Null, started_at: None, finished_at: None };
                self.open(ContentBlock::ToolCall(call));
            }
            StreamEvent::TextDelta { delta } => {
                let thinking = self.blocks.iter_mut().rev().find_map(|block| match block {
                    ContentBlock::Thinking(thinking) if thinking.started_at.is_some() => Some(thinking),
                    _ => None,
                });
                if let Some(thinking) = thinking {
                    thinking.finished_at.get_or_insert(at);
                }
                match self.open_block() {
                    Some(ContentBlock::Text(text)) => text.text.push_str(&delta),
                    _ => self.open(ContentBlock::Text(TextContent { text: delta.clone() })),
                }
                return Some(TurnEvent::Delta { delta, at });
            }
            StreamEvent::ThinkingDelta { delta } => {
                match self.open_block() {
                    Some(ContentBlock::Thinking(thinking)) => {
                        thinking.thinking.push_str(&delta);
                        thinking.started_at.get_or_insert(at);
                    }
                    _ => self.open(thinking(delta.clone(), Some(at))),
                }
                return Some(TurnEvent::ThinkingDelta { delta, at });
            }
            StreamEvent::ToolCallDelta { delta } => {
                if matches!(self.open_block(), Some(ContentBlock::ToolCall(_))) {
                    self.arguments.push_str(&delta);
                }
            }
            StreamEvent::TextEnd => self.seal(None),
            StreamEvent::ThinkingEnd { signature } => self.seal(signature),
            StreamEvent::ToolCallEnd { call } => {
                self.seal(None);
                let streamed = self
                    .blocks
                    .iter_mut()
                    .find(|block| matches!(block, ContentBlock::ToolCall(streamed) if streamed.id == call.id));
                match streamed {
                    Some(block) => *block = ContentBlock::ToolCall(call),
                    None => self.blocks.push(ContentBlock::ToolCall(call)),
                }
            }
            StreamEvent::Done { stop_reason, usage } => {
                self.stop_reason = stop_reason;
                self.usage = usage;
            }
        }
        None
    }

    fn open(&mut self, block: ContentBlock) {
        self.seal(None);
        self.blocks.push(block);
        self.open = true;
    }

    fn open_block(&mut self) -> Option<&mut ContentBlock> {
        if self.open { self.blocks.last_mut() } else { None }
    }

    /// Closes the open block: a thinking block takes `signature`, a tool call parses its arguments, keeping
    /// them as a string when they are not JSON.
    fn seal(&mut self, signature: Option<String>) {
        if !mem::take(&mut self.open) {
            return;
        }
        match self.blocks.last_mut() {
            Some(ContentBlock::Thinking(thinking)) => thinking.signature = signature,
            Some(ContentBlock::ToolCall(call)) => {
                let raw = mem::take(&mut self.arguments);
                call.arguments = serde_json::from_str(&raw).unwrap_or(Value::String(raw));
            }
            Some(ContentBlock::Text(_)) | None => {}
        }
    }
}

fn thinking(text: String, started_at: Option<DateTime<Utc>>) -> ContentBlock {
    ContentBlock::Thinking(ThinkingContent { thinking: text, signature: None, started_at, finished_at: None })
}
