use std::collections::HashSet;

use lemma_core::{ContentBlock, Message};

pub(crate) fn for_model(
    messages: Vec<Message>,
    tool_calling: bool,
    thinking_enabled: bool,
) -> Vec<Message> {
    let answered: HashSet<String> = if tool_calling {
        messages
            .iter()
            .filter_map(|message| match message {
                Message::ToolResult { tool_call_id, .. } => Some(tool_call_id.clone()),
                Message::User { .. } | Message::Assistant { .. } => None,
            })
            .collect()
    } else {
        HashSet::new()
    };
    messages
        .into_iter()
        .filter_map(|message| match message {
            Message::Assistant {
                content,
                stop_reason,
                usage,
            } => {
                let mut replayed = Vec::with_capacity(content.len());
                let mut substantive = false;
                for block in content {
                    match &block {
                        ContentBlock::ToolCall(call)
                            if tool_calling && answered.contains(&call.id) =>
                        {
                            substantive = true;
                        }
                        ContentBlock::Thinking(_) if thinking_enabled => {
                            substantive |= tool_calling;
                        }
                        ContentBlock::Text(text) => substantive |= !text.text.is_empty(),
                        ContentBlock::ToolCall(_)
                        | ContentBlock::Thinking(_)
                        | ContentBlock::WebSearch(_) => continue,
                    }
                    replayed.push(block);
                }
                substantive.then_some(Message::Assistant {
                    content: replayed,
                    stop_reason,
                    usage,
                })
            }
            tool @ Message::ToolResult { .. } => tool_calling.then_some(tool),
            user @ Message::User { .. } => Some(user),
        })
        .collect()
}
