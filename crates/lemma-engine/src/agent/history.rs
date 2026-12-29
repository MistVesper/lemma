use std::collections::HashSet;
use std::sync::Arc;

use lemma_core::{ContentBlock, Message, ThinkingContent, ToolCall};
use lemma_session::Message as StoredMessage;

/// The messages `entries` contribute to a request to `target_model` on the endpoint
/// `target_endpoint_id`. Replay data is kept only on messages that the same model generated through
/// the same endpoint, because it is specific to the API format. An assistant message is left out
/// unless it holds visible text or an answered tool call, so a turn stopped while the model was
/// still thinking stays in the session log only.
pub(crate) fn for_model(
    entries: &[Arc<StoredMessage>],
    target_endpoint_id: &str,
    target_model: &str,
    tool_calling: bool,
    thinking_enabled: bool,
) -> Vec<Message> {
    let answered: HashSet<&str> = if tool_calling {
        entries
            .iter()
            .filter_map(|entry| match &entry.body {
                Message::ToolResult { tool_call_id, .. } => Some(tool_call_id.as_str()),
                Message::User { .. } | Message::Assistant { .. } => None,
            })
            .collect()
    } else {
        HashSet::new()
    };

    entries
        .iter()
        .filter_map(|entry| {
            let same_origin = entry.endpoint_id.as_deref() == Some(target_endpoint_id)
                && entry.model.as_deref() == Some(target_model);
            match &entry.body {
                Message::Assistant {
                    content,
                    stop_reason,
                    usage,
                } => {
                    let mut replayed = Vec::with_capacity(content.len());
                    let mut substantive = false;
                    for block in content {
                        match block {
                            ContentBlock::ToolCall(call)
                                if tool_calling && answered.contains(call.id.as_str()) =>
                            {
                                substantive = true;
                                replayed.push(ContentBlock::ToolCall(ToolCall {
                                    id: call.id.clone(),
                                    name: call.name.clone(),
                                    arguments: call.arguments.clone(),
                                    invalid_arguments: None,
                                    replay: same_origin.then(|| call.replay.clone()).flatten(),
                                }));
                            }
                            ContentBlock::Thinking(thinking) if thinking_enabled => {
                                let replay = same_origin.then(|| thinking.replay.clone()).flatten();
                                if replay.is_none() && thinking.thinking.is_empty() {
                                    continue;
                                }
                                replayed.push(ContentBlock::Thinking(ThinkingContent {
                                    thinking: thinking.thinking.clone(),
                                    replay,
                                    started_at: thinking.started_at,
                                    finished_at: thinking.finished_at,
                                }));
                            }
                            ContentBlock::Text(text) => {
                                substantive |= !text.text.trim().is_empty();
                                replayed.push(ContentBlock::Text(text.clone()));
                            }
                            ContentBlock::ToolCall(_)
                            | ContentBlock::Thinking(_)
                            | ContentBlock::WebSearch(_) => {}
                        }
                    }
                    substantive.then_some(Message::Assistant {
                        content: replayed,
                        stop_reason: *stop_reason,
                        usage: *usage,
                    })
                }
                tool @ Message::ToolResult { .. } => tool_calling.then(|| tool.clone()),
                Message::User { content, .. } => Some(Message::User {
                    content: content.clone(),
                    context_update: entry
                        .context_update
                        .as_ref()
                        .map(|update| update.text.clone()),
                }),
            }
        })
        .collect()
}

#[cfg(test)]
mod tests {
    use std::sync::Arc;

    use chrono::Utc;
    use lemma_core::{
        ContentBlock, Message, StopReason, TextContent, ThinkingContent, ThinkingReplay, ToolCall,
        ToolCallReplay,
    };
    use lemma_session::{Message as StoredMessage, MessageStatus};
    use serde_json::json;
    use uuid::Uuid;

    use super::for_model;

    const ENDPOINT: &str = "vendor:anthropic-messages";

    fn stored(body: Message) -> Arc<StoredMessage> {
        Arc::new(StoredMessage {
            id: Uuid::new_v4(),
            parent_id: None,
            body,
            context_update: None,
            status: MessageStatus::Aborted,
            failure: None,
            endpoint_id: Some(ENDPOINT.to_owned()),
            model: Some("m".to_owned()),
            api_format: None,
            label: None,
            created_at: Utc::now(),
        })
    }

    fn user(content: &str) -> Message {
        Message::User {
            content: vec![text(content)],
            context_update: None,
        }
    }

    fn assistant(content: Vec<ContentBlock>) -> Message {
        Message::Assistant {
            content,
            stop_reason: StopReason::Aborted,
            usage: None,
        }
    }

    fn tool_result(id: &str) -> Message {
        Message::ToolResult {
            tool_call_id: id.to_owned(),
            tool_name: "shell".to_owned(),
            content: vec![text("ok")],
            is_error: false,
            details: None,
            started_at: None,
            finished_at: None,
        }
    }

    fn text(text: &str) -> ContentBlock {
        ContentBlock::Text(TextContent {
            text: text.to_owned(),
        })
    }

    fn signed_thinking() -> ContentBlock {
        ContentBlock::Thinking(ThinkingContent {
            thinking: "plan".to_owned(),
            replay: Some(ThinkingReplay::Anthropic {
                signature: "sig".to_owned(),
            }),
            started_at: None,
            finished_at: None,
        })
    }

    fn call(id: &str) -> ContentBlock {
        ContentBlock::ToolCall(ToolCall::from_value(id, "shell", json!({}), None))
    }

    #[test]
    fn a_reply_without_visible_text_or_an_answered_call_is_not_sent() {
        for content in [
            Vec::new(),
            vec![signed_thinking()],
            vec![signed_thinking(), text(" \n")],
            vec![signed_thinking(), call("unanswered")],
        ] {
            let entries = [user("first"), assistant(content.clone()), user("second")].map(stored);

            let sent = for_model(&entries, ENDPOINT, "m", true, true);

            assert_eq!(sent, [user("first"), user("second")], "{content:?}");
        }
    }

    #[test]
    fn a_reply_with_text_or_an_answered_call_keeps_its_thinking() {
        let answered = assistant(vec![signed_thinking(), call("a")]);
        let visible = assistant(vec![signed_thinking(), text("Done.")]);
        let entries = [answered, tool_result("a"), visible];

        let sent = for_model(&entries.clone().map(stored), ENDPOINT, "m", true, true);

        assert_eq!(sent, entries);
    }

    #[test]
    fn replay_data_stays_with_the_endpoint_and_model_that_generated_it() {
        let responses = "openai:openai-responses";
        let completions = "openai:openai-chat-completions";
        let blocks = |thinking_replay, call_replay| {
            vec![
                ContentBlock::Thinking(ThinkingContent {
                    thinking: "plan".to_owned(),
                    replay: thinking_replay,
                    started_at: None,
                    finished_at: None,
                }),
                ContentBlock::ToolCall(ToolCall::from_value("a", "shell", json!({}), call_replay)),
            ]
        };
        let original = blocks(
            Some(ThinkingReplay::OpenAiResponses {
                id: "rs_1".to_owned(),
                encrypted_content: Some("sealed".to_owned()),
            }),
            Some(ToolCallReplay::OpenAiResponses {
                item_id: "fc_1".to_owned(),
            }),
        );
        let stripped = blocks(None, None);

        for origin in [responses, completions] {
            let mut entries = [assistant(original.clone()), tool_result("a")].map(stored);
            Arc::make_mut(&mut entries[0]).endpoint_id = Some(origin.to_owned());
            Arc::make_mut(&mut entries[0]).model = Some("gpt-5.4".to_owned());

            for (target, model, expected) in [
                (responses, "gpt-5.4", origin == responses),
                (completions, "gpt-5.4", origin == completions),
                (origin, "gpt-5.4-mini", false),
            ] {
                let sent = for_model(&entries, target, model, true, true);

                let content = if expected { &original } else { &stripped };
                assert_eq!(
                    sent,
                    [assistant(content.clone()), tool_result("a")],
                    "{origin} to {target} with {model}"
                );
            }
        }
    }
}
