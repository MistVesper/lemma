//! Messages and events the engine sends.

use lemma_core::wire::{
    BlockDelta, ContentBlock, ListMessagesReply, Message, MessageRole, MessageStatus, Session,
    SessionControl, SessionEventKind, StepStart, ThinkingBlock, ToolCallBlock, ToolCallOutput,
    ToolCallStart, ToolResult, TurnStart,
};
use lemma_core::{Failure, FailureReason, Usage};

pub(crate) const ENDPOINT: &str = "p1:openai-responses";
pub(crate) const MODEL: &str = "m1";

fn message(id: &str, parent_id: Option<&str>, role: MessageRole) -> Message {
    Message {
        id: id.to_owned(),
        parent_id: parent_id.map(str::to_owned),
        role,
        blocks: Vec::new(),
        endpoint_id: None,
        model: None,
        usage: None,
        status: MessageStatus::Done,
        created_at: 1_000,
        failure: None,
        tool_result: None,
        label: None,
        content_filtered: false,
    }
}

pub(crate) fn text(text: &str) -> ContentBlock {
    ContentBlock::Text(text.to_owned())
}

pub(crate) fn thinking(
    text: &str,
    started_at: Option<i64>,
    finished_at: Option<i64>,
) -> ContentBlock {
    ContentBlock::Thinking(ThinkingBlock {
        thinking: text.to_owned(),
        started_at,
        finished_at,
    })
}

pub(crate) fn call(id: &str, name: &str, arguments: &str) -> ContentBlock {
    ContentBlock::ToolCall(ToolCallBlock {
        id: id.to_owned(),
        name: name.to_owned(),
        arguments: arguments.to_owned(),
    })
}

pub(crate) fn user(id: &str, parent_id: Option<&str>, question: &str) -> Message {
    Message {
        blocks: vec![text(question)],
        ..message(id, parent_id, MessageRole::User)
    }
}

pub(crate) fn assistant(id: &str, parent_id: &str, blocks: Vec<ContentBlock>) -> Message {
    Message {
        blocks,
        endpoint_id: Some(ENDPOINT.to_owned()),
        model: Some(MODEL.to_owned()),
        ..message(id, Some(parent_id), MessageRole::Assistant)
    }
}

pub(crate) fn answer(id: &str, parent_id: &str, reply: &str) -> Message {
    assistant(id, parent_id, vec![text(reply)])
}

/// A reply that consumed `input` tokens and produced one.
pub(crate) fn metered(id: &str, parent_id: &str, input: i64) -> Message {
    Message {
        usage: Some(tokens(input, 1)),
        ..answer(id, parent_id, id)
    }
}

pub(crate) fn tokens(input: i64, output: i64) -> Usage {
    Usage {
        input,
        output,
        ..Usage::default()
    }
}

pub(crate) fn aborted(id: &str, parent_id: &str) -> Message {
    Message {
        status: MessageStatus::Aborted,
        ..assistant(id, parent_id, Vec::new())
    }
}

pub(crate) fn failed(id: &str, parent_id: &str, failure: Failure) -> Message {
    Message {
        status: MessageStatus::Error,
        failure: Some(failure),
        ..assistant(id, parent_id, Vec::new())
    }
}

pub(crate) fn result(id: &str, parent_id: &str, call_id: &str, output: &str) -> Message {
    Message {
        blocks: vec![text(output)],
        tool_result: Some(ToolResult {
            tool_call_id: call_id.to_owned(),
            tool_name: "bash".to_owned(),
            is_error: false,
            details: None,
            started_at: Some(2_000),
            finished_at: Some(3_000),
        }),
        ..message(id, Some(parent_id), MessageRole::Tool)
    }
}

pub(crate) fn failed_result(id: &str, parent_id: &str, call_id: &str) -> Message {
    let mut message = result(id, parent_id, call_id, "boom");
    if let Some(result) = &mut message.tool_result {
        result.is_error = true;
    }
    message
}

pub(crate) fn snapshot(
    messages: Vec<Message>,
    active_message_id: Option<&str>,
) -> ListMessagesReply {
    ListMessagesReply {
        leaf_id: messages.last().map(|message| message.id.clone()),
        messages,
        active_message_id: active_message_id.map(str::to_owned),
        control: SessionControl::Yours,
        draft: String::new(),
    }
}

/// The idle session of [`Host`](crate::host::Host) as its client lists it at leaf `leaf_id`.
pub(crate) fn session_at(leaf_id: &str) -> Session {
    Session {
        id: "s1".to_owned(),
        title: String::new(),
        leaf_id: Some(leaf_id.to_owned()),
        updated_at: 1,
        directories: Vec::new(),
        active_message_id: None,
        last_run: None,
        control: SessionControl::Yours,
        draft: String::new(),
    }
}

pub(crate) fn failure(reason: FailureReason) -> Failure {
    Failure::new(reason, "detail".to_owned())
}

pub(crate) fn turn_started(id: &str, parent_id: Option<&str>, question: &str) -> SessionEventKind {
    SessionEventKind::TurnStarted(TurnStart {
        message_id: id.to_owned(),
        parent_id: parent_id.map(str::to_owned),
        content: question.to_owned(),
        endpoint_id: ENDPOINT.to_owned(),
        model: MODEL.to_owned(),
    })
}

pub(crate) fn step_started(id: &str, parent_id: &str) -> SessionEventKind {
    SessionEventKind::StepStarted(StepStart {
        message_id: id.to_owned(),
        parent_id: parent_id.to_owned(),
        endpoint_id: ENDPOINT.to_owned(),
        model: MODEL.to_owned(),
    })
}

fn delta(block_index: i32, content: &str) -> BlockDelta {
    BlockDelta {
        block_index,
        content: content.to_owned(),
    }
}

pub(crate) fn text_delta(block_index: i32, content: &str) -> SessionEventKind {
    SessionEventKind::TextDelta(delta(block_index, content))
}

pub(crate) fn thinking_delta(block_index: i32, content: &str) -> SessionEventKind {
    SessionEventKind::ThinkingDelta(delta(block_index, content))
}

pub(crate) fn tool_started(block_index: i32, call_id: &str, arguments: &str) -> SessionEventKind {
    SessionEventKind::ToolCallStarted(ToolCallStart {
        block_index,
        call_id: call_id.to_owned(),
        name: "bash".to_owned(),
        arguments: arguments.to_owned(),
    })
}

pub(crate) fn tool_output(call_id: &str, output: &str) -> SessionEventKind {
    SessionEventKind::ToolCallUpdated(ToolCallOutput {
        call_id: call_id.to_owned(),
        output_delta: output.to_owned(),
    })
}

pub(crate) fn settled(message: Message) -> SessionEventKind {
    SessionEventKind::MessageSettled(Box::new(message))
}
