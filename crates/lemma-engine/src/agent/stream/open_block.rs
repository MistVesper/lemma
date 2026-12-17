use chrono::{DateTime, Utc};
use lemma_core::{ContentBlock, TextContent, ThinkingContent, ThinkingReplay, ToolCall};

/// The content block a step is still streaming into.
pub(super) enum OpenBlock {
    Text(String),
    Thinking {
        text: String,
        started_at: Option<DateTime<Utc>>,
        finished_at: Option<DateTime<Utc>>,
    },
    ToolCall {
        id: String,
        name: String,
        arguments: String,
    },
}

impl OpenBlock {
    pub(super) fn empty_thinking() -> Self {
        Self::Thinking {
            text: String::new(),
            started_at: None,
            finished_at: None,
        }
    }

    pub(super) fn close(self, replay: Option<ThinkingReplay>) -> ContentBlock {
        match self {
            Self::Text(text) => ContentBlock::Text(TextContent { text }),
            Self::Thinking {
                text,
                started_at,
                finished_at,
            } => ContentBlock::Thinking(ThinkingContent {
                thinking: text,
                replay,
                started_at,
                finished_at,
            }),
            Self::ToolCall {
                id,
                name,
                arguments,
            } => ContentBlock::ToolCall(ToolCall::from_raw_arguments(id, name, &arguments, None)),
        }
    }
}
