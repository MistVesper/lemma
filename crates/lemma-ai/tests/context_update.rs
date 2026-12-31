//! Where each API format puts the context that changed with a user message.

mod common;

use std::error::Error;

use lemma_ai::{ModelRequest, ResolvedWireParams};
use lemma_core::{ApiFormat, CapabilityKey, ContentBlock, Message, StopReason};
use serde_json::{Value, json};

use crate::common::{
    ScriptedTransport, assistant, call, collect, endpoint, text, tool_result, user,
};

/// A user message sent when the context changed to `context`.
fn updated(context: &str, message: &str) -> Message {
    Message::User {
        content: vec![text(message)],
        context_update: Some(context.to_owned()),
    }
}

/// Two turns, of which only the first changed the context.
fn two_turns() -> Vec<Message> {
    vec![
        updated("ctx", "Hi"),
        assistant(vec![text("Hello.")], StopReason::Stop),
        user("Thanks"),
    ]
}

/// The body sent for `messages` to a model that does or does not accept instructions between
/// turns.
async fn sent(
    api_format: ApiFormat,
    inline_instructions: bool,
    messages: Vec<Message>,
) -> Result<Value, Box<dyn Error>> {
    let transport = ScriptedTransport::streaming("");
    let request = ModelRequest {
        model: "m".to_owned(),
        messages,
        capabilities: inline_instructions
            .then_some(CapabilityKey::InlineInstructions)
            .into_iter()
            .collect(),
        wire: ResolvedWireParams {
            stream: Some(true),
            ..Default::default()
        },
        ..Default::default()
    };
    let _ = collect(&transport, endpoint(api_format), request).await;
    Ok(transport.sent()[0].body.clone().ok_or("missing body")?)
}

/// The role of every message in `list` with its text, whichever shape the text has.
fn turns(list: &Value) -> Vec<(String, String)> {
    let text = |content: &Value| match content.as_array() {
        Some(blocks) => blocks
            .iter()
            .map(|block| block["text"].as_str().unwrap_or("<other>"))
            .collect::<Vec<_>>()
            .join("|"),
        None => content.as_str().unwrap_or_default().to_owned(),
    };
    list.as_array()
        .into_iter()
        .flatten()
        .map(|turn| {
            let role = turn["role"].as_str().unwrap_or_default().to_owned();
            (role, text(&turn["content"]))
        })
        .collect()
}

fn expected(turns: &[(&str, &str)]) -> Vec<(String, String)> {
    turns
        .iter()
        .map(|(role, text)| ((*role).to_owned(), (*text).to_owned()))
        .collect()
}

#[tokio::test]
async fn openai_formats_send_the_context_as_its_own_message_before_the_user_message()
-> Result<(), Box<dyn Error>> {
    for (api_format, list, inline_role) in [
        (ApiFormat::OpenAiChatCompletions, "messages", "system"),
        (ApiFormat::OpenAiResponses, "input", "developer"),
    ] {
        for (inline, role) in [(true, inline_role), (false, "user")] {
            let body = sent(api_format, inline, two_turns()).await?;
            assert_eq!(
                turns(&body[list]),
                expected(&[
                    (role, "ctx"),
                    ("user", "Hi"),
                    ("assistant", "Hello."),
                    ("user", "Thanks"),
                ]),
                "{api_format:?}, inline instructions: {inline}"
            );
        }
    }
    Ok(())
}

#[tokio::test]
async fn anthropic_sends_the_context_as_a_system_message_after_the_user_message()
-> Result<(), Box<dyn Error>> {
    let mut messages = two_turns();
    messages.push(assistant(vec![text("Welcome.")], StopReason::Stop));
    messages.push(updated("ctx2", "Go on"));

    let body = sent(ApiFormat::AnthropicMessages, true, messages).await?;

    assert_eq!(
        turns(&body["messages"]),
        expected(&[
            ("user", "Hi"),
            ("system", "ctx"),
            ("assistant", "Hello."),
            ("user", "Thanks"),
            ("assistant", "Welcome."),
            ("user", "Go on"),
            ("system", "ctx2"),
        ])
    );
    Ok(())
}

#[tokio::test]
async fn anthropic_keeps_system_messages_behind_every_user_message_before_a_reply()
-> Result<(), Box<dyn Error>> {
    let use_tool = vec![ContentBlock::ToolCall(call("c1", "bash", json!({})))];
    let messages = vec![
        updated("ctx", "Hi"),
        assistant(use_tool, StopReason::ToolUse),
        tool_result("c1", "bash", "ok", false),
        updated("ctx2", "Stop"),
        updated("ctx3", "Go on"),
        assistant(vec![text("Done.")], StopReason::Stop),
    ];

    let body = sent(ApiFormat::AnthropicMessages, true, messages).await?;

    assert_eq!(
        turns(&body["messages"]),
        expected(&[
            ("user", "Hi"),
            ("system", "ctx"),
            ("assistant", "<other>"),
            ("user", "<other>"),
            ("user", "Stop"),
            ("user", "Go on"),
            ("system", "ctx2"),
            ("system", "ctx3"),
            ("assistant", "Done."),
        ])
    );
    Ok(())
}

#[tokio::test]
async fn anthropic_puts_the_context_in_the_user_message_of_a_model_without_inline_instructions()
-> Result<(), Box<dyn Error>> {
    let body = sent(ApiFormat::AnthropicMessages, false, two_turns()).await?;

    assert_eq!(
        turns(&body["messages"]),
        expected(&[
            ("user", "ctx|Hi"),
            ("assistant", "Hello."),
            ("user", "Thanks")
        ])
    );
    Ok(())
}

#[tokio::test]
async fn gemini_puts_the_context_in_the_part_before_the_user_text() -> Result<(), Box<dyn Error>> {
    let body = sent(ApiFormat::GoogleGenerativeAi, true, two_turns()).await?;

    assert_eq!(
        body["contents"][0],
        json!({ "role": "user", "parts": [{ "text": "ctx" }, { "text": "Hi" }] })
    );
    assert_eq!(
        body["contents"][2],
        json!({ "role": "user", "parts": [{ "text": "Thanks" }] })
    );
    Ok(())
}
