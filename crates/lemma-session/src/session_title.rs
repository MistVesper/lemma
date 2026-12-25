use std::sync::Arc;

use chrono::{DateTime, Utc};
use lemma_core::{ContentBlock, Message as CoreMessage};

use crate::message::Message as StoredMessage;
use crate::session::Session;

/// Characters a derived title keeps of the line it comes from.
const MAX_CHARS: usize = 28;

/// The title an untitled `session` takes from the first user message among `messages`, with the
/// creation time of that message; `None` when the session is titled or no such message has text.
#[must_use]
pub fn initial_title(
    session: &Session,
    messages: &[Arc<StoredMessage>],
) -> Option<(String, DateTime<Utc>)> {
    if !session.title.is_empty() {
        return None;
    }
    let question = messages
        .iter()
        .find(|message| matches!(message.body, CoreMessage::User { .. }))?;
    let text = question
        .body
        .content()
        .iter()
        .find_map(|block| match block {
            ContentBlock::Text(text) => Some(text.text.as_str()),
            _ => None,
        })?;
    Some((title_of(text)?, question.created_at))
}

/// The first line of `text` that is not blank, with each run of whitespace as one space, cut
/// after [`MAX_CHARS`] characters.
fn title_of(text: &str) -> Option<String> {
    let line = text.lines().find(|line| !line.trim().is_empty())?;
    let words: Vec<&str> = line.split_whitespace().collect();
    let mut title = words.join(" ");
    if let Some((end, _)) = title.char_indices().nth(MAX_CHARS) {
        title.truncate(end);
        title.push('…');
    }
    Some(title)
}

#[cfg(test)]
mod tests {
    use lemma_core::{StopReason, TextContent};
    use uuid::Uuid;

    use crate::message::MessageStatus;

    use super::*;

    fn session(title: &str) -> Session {
        Session {
            id: Uuid::from_u128(1),
            title: title.to_owned(),
            leaf_id: None,
            directories: Vec::new(),
            updated_at: DateTime::UNIX_EPOCH,
        }
    }

    fn user(text: &str) -> CoreMessage {
        CoreMessage::User {
            content: vec![ContentBlock::Text(TextContent {
                text: text.to_owned(),
            })],
            context_update: None,
        }
    }

    fn message(body: CoreMessage, nanos: i64) -> Arc<StoredMessage> {
        let at = DateTime::from_timestamp_nanos(nanos);
        Arc::new(StoredMessage {
            id: Uuid::from_u128(2),
            parent_id: None,
            body,
            context_update: None,
            status: MessageStatus::Done,
            failure: None,
            provider_id: None,
            model: None,
            api_format: None,
            label: None,
            created_at: at,
        })
    }

    #[test]
    fn a_title_is_the_first_line_with_text_on_one_line_of_28_characters() {
        let ascii_28 = "a".repeat(28);
        let cjk_28 = "会".repeat(28);
        for (text, expected) in [
            ("hello", Some("hello".to_owned())),
            (
                " \n\t\r\n  整理 \t\u{3000} the   report \r\nsecond",
                Some("整理 the report".to_owned()),
            ),
            (&ascii_28, Some(ascii_28.clone())),
            (&format!("{ascii_28}b"), Some(format!("{ascii_28}…"))),
            (&cjk_28, Some(cjk_28.clone())),
            (&format!("{cjk_28}话\nmore"), Some(format!("{cjk_28}…"))),
            (&format!("  {cjk_28}  "), Some(cjk_28.clone())),
            ("", None),
            (" \n\t\n", None),
        ] {
            assert_eq!(title_of(text), expected, "{text:?}");
        }
    }

    #[test]
    fn only_an_untitled_session_takes_the_title_of_its_first_user_message() {
        let answer = CoreMessage::Assistant {
            content: user("answer").content().to_vec(),
            stop_reason: StopReason::Stop,
            usage: None,
        };
        let messages = [
            message(answer, 1),
            message(user("first"), 2),
            message(user("second"), 3),
        ];

        assert_eq!(
            initial_title(&session(""), &messages),
            Some(("first".to_owned(), DateTime::from_timestamp_nanos(2)))
        );
        assert_eq!(initial_title(&session("Plans"), &messages), None);
        assert_eq!(initial_title(&session(""), &messages[..1]), None);
    }
}
