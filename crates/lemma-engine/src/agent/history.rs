use std::collections::HashSet;
use std::sync::Arc;

use lemma_core::{ContentBlock, Message, ThinkingContent, ToolCall};
use lemma_store::session::Message as StoredMessage;
use uuid::Uuid;

pub(crate) fn for_model(
    entries: &[Arc<StoredMessage>],
    target_provider_id: Uuid,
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
            let same_origin = entry.provider_id == Some(target_provider_id)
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
                                substantive |= replay.is_some();
                                replayed.push(ContentBlock::Thinking(ThinkingContent {
                                    thinking: thinking.thinking.clone(),
                                    replay,
                                    started_at: thinking.started_at,
                                    finished_at: thinking.finished_at,
                                }));
                            }
                            ContentBlock::Text(text) => {
                                substantive |= !text.text.is_empty();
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
                user @ Message::User { .. } => Some(user.clone()),
            }
        })
        .collect()
}
