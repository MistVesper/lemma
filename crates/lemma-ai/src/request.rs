use lemma_core::{CapabilityKey, ContentBlock, Message};
use serde::Serialize;
use serde_json::{Map, Value};

use crate::model_request::ModelRequest;

pub(crate) fn text_of(content: &[ContentBlock]) -> String {
    content
        .iter()
        .filter_map(|b| match b {
            ContentBlock::Text(t) => Some(t.text.as_str()),
            _ => None,
        })
        .collect()
}

pub(crate) fn stringify_args(args: &Map<String, Value>) -> String {
    serde_json::to_string(args).unwrap_or_default()
}

#[derive(Serialize)]
pub(crate) struct OpenAiMessage<'msg> {
    role: &'static str,
    content: String,
    #[serde(skip_serializing_if = "Option::is_none")]
    reasoning_content: Option<String>,
    #[serde(skip_serializing_if = "Vec::is_empty")]
    tool_calls: Vec<OpenAiToolCall<'msg>>,
    #[serde(skip_serializing_if = "Option::is_none")]
    tool_call_id: Option<&'msg str>,
}

#[derive(Serialize)]
struct OpenAiToolCall<'msg> {
    id: &'msg str,
    #[serde(rename = "type")]
    kind: &'static str,
    function: OpenAiToolFunction<'msg>,
}

#[derive(Serialize)]
struct OpenAiToolFunction<'msg> {
    name: &'msg str,
    arguments: String,
}

/// Encodes the system prompt followed by the history. A context update precedes its user
/// message, as an instruction when the model accepts those between turns.
pub(crate) fn openai_messages(request: &ModelRequest) -> Vec<OpenAiMessage<'_>> {
    let instruction_role = if request.capabilities.contains(&CapabilityKey::DeveloperRole) {
        "developer"
    } else {
        "system"
    };
    let context_role = if request
        .capabilities
        .contains(&CapabilityKey::InlineInstructions)
    {
        instruction_role
    } else {
        "user"
    };
    let always_replay = request
        .capabilities
        .contains(&CapabilityKey::AlwaysReplayReasoning);
    let mut out = Vec::with_capacity(request.messages.len() + 2);
    if let Some(prompt) = &request.system_prompt {
        out.push(plain(instruction_role, prompt.clone()));
    }
    for message in &request.messages {
        match message {
            Message::User {
                content,
                context_update,
            } => {
                if let Some(context) = context_update {
                    out.push(plain(context_role, context.clone()));
                }
                out.push(plain("user", text_of(content)));
            }
            Message::Assistant { content, .. } => out.push(OpenAiMessage {
                reasoning_content: reasoning_content(content, always_replay),
                tool_calls: tool_calls(content),
                ..plain("assistant", text_of(content))
            }),
            Message::ToolResult {
                tool_call_id,
                content,
                ..
            } => out.push(OpenAiMessage {
                tool_call_id: Some(tool_call_id),
                ..plain("tool", text_of(content))
            }),
        }
    }
    out
}

fn plain(role: &'static str, content: String) -> OpenAiMessage<'static> {
    OpenAiMessage {
        role,
        content,
        reasoning_content: None,
        tool_calls: Vec::new(),
        tool_call_id: None,
    }
}

/// The reasoning text an assistant message sends. Reasoning another API format signed is
/// left out, unless the endpoint requires the field on every message: it then receives all
/// reasoning text, or an empty string.
fn reasoning_content(content: &[ContentBlock], always_replay: bool) -> Option<String> {
    let reasoning: String = content
        .iter()
        .filter_map(|block| match block {
            ContentBlock::Thinking(thinking) if always_replay || thinking.replay.is_none() => {
                Some(thinking.thinking.as_str())
            }
            _ => None,
        })
        .collect();
    (always_replay || !reasoning.is_empty()).then_some(reasoning)
}

fn tool_calls(content: &[ContentBlock]) -> Vec<OpenAiToolCall<'_>> {
    content
        .iter()
        .filter_map(|block| match block {
            ContentBlock::ToolCall(call) => Some(OpenAiToolCall {
                id: &call.id,
                kind: "function",
                function: OpenAiToolFunction {
                    name: &call.name,
                    arguments: stringify_args(&call.arguments),
                },
            }),
            _ => None,
        })
        .collect()
}
