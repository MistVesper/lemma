use lemma_core::failure::invalid_argument;
use lemma_core::{Message, ModelRequest, ToolSpec, block_payload_bytes, json_payload_bytes};
use lemma_proto::lemma::v1;
use lemma_proto::lemma::v1::Failure;

/// Bytes one token is estimated to hold.
const BYTES_PER_TOKEN: usize = 4;

/// The failure that keeps `request` from being sent when its estimated size exceeds
/// `context_window`, or `None` when the request fits.
pub(crate) fn over_context(request: &ModelRequest, context_window: u32) -> Option<Failure> {
    let estimated = estimated_tokens(request);
    (estimated > u64::from(context_window)).then(|| {
        invalid_argument(
            v1::invalid_argument::Reason::ContextLimit,
            format!(
                "estimated {estimated} tokens exceed the model's {context_window}-token context window"
            ),
        )
    })
}

/// Estimated tokens `request` sends: the tokens the provider counted for the last reply that
/// reported usage plus an estimate of every message appended after it, or an estimate of the
/// whole request when no reply reported usage.
fn estimated_tokens(request: &ModelRequest) -> u64 {
    let reported = request
        .messages
        .iter()
        .enumerate()
        .rev()
        .find_map(|(index, message)| match message {
            Message::Assistant {
                usage: Some(usage), ..
            } => Some((index, usage.input + usage.output)),
            Message::User { .. }
            | Message::Assistant { usage: None, .. }
            | Message::ToolResult { .. } => None,
        });
    match reported {
        Some((index, tokens)) => {
            let counted = u64::try_from(tokens).unwrap_or_default();
            let appended: u64 = request.messages[index + 1..]
                .iter()
                .map(|message| tokens_of(message_bytes(message)))
                .sum();
            counted + appended
        }
        None => {
            let system = request.system_prompt.as_ref().map_or(0, String::len);
            let tools: usize = request.tools.iter().map(tool_bytes).sum();
            let messages: usize = request.messages.iter().map(message_bytes).sum();
            tokens_of(system + tools + messages)
        }
    }
}

fn tokens_of(bytes: usize) -> u64 {
    bytes.div_ceil(BYTES_PER_TOKEN) as u64
}

fn message_bytes(message: &Message) -> usize {
    message.content().iter().map(block_payload_bytes).sum()
}

fn tool_bytes(spec: &ToolSpec) -> usize {
    spec.name.len() + spec.description.len() + json_payload_bytes(&spec.parameters)
}

#[cfg(test)]
mod tests {
    use lemma_core::failure::invalid_argument;
    use lemma_core::{
        ContentBlock, Message, ModelRequest, StopReason, TextContent, ToolSpec, Usage,
    };
    use lemma_proto::lemma::v1;

    use super::{estimated_tokens, over_context, tokens_of};

    fn user(text: &str) -> Message {
        Message::User {
            content: vec![ContentBlock::Text(TextContent {
                text: text.to_owned(),
            })],
        }
    }

    fn assistant(text: &str, usage: Option<Usage>) -> Message {
        Message::Assistant {
            content: vec![ContentBlock::Text(TextContent {
                text: text.to_owned(),
            })],
            stop_reason: StopReason::Stop,
            usage,
        }
    }

    fn tool_result(text: &str) -> Message {
        Message::ToolResult {
            tool_call_id: "c1".to_owned(),
            tool_name: "bash".to_owned(),
            content: vec![ContentBlock::Text(TextContent {
                text: text.to_owned(),
            })],
            is_error: false,
            details: None,
            started_at: None,
            finished_at: None,
        }
    }

    fn request(messages: Vec<Message>) -> ModelRequest {
        ModelRequest {
            messages,
            ..Default::default()
        }
    }

    #[test]
    fn a_request_without_reported_usage_estimates_everything_it_sends() {
        let mut req = request(vec![user("hello"), assistant("hi", None)]);
        req.system_prompt = Some("be brief".to_owned());
        req.tools = vec![ToolSpec {
            name: "bash".to_owned(),
            description: "runs a command".to_owned(),
            parameters: serde_json::json!({ "command": { "type": "string" } }),
        }];

        assert_eq!(
            estimated_tokens(&req),
            tokens_of(
                "be brief".len()
                    + "bash".len()
                    + "runs a command".len()
                    + "command".len()
                    + "type".len()
                    + "string".len()
                    + "hello".len()
                    + "hi".len()
            ),
            "system prompt, tool specs, and every message count"
        );
    }

    #[test]
    fn a_reply_that_reported_usage_counts_only_what_follows_it() {
        let req = request(vec![
            user("first"),
            assistant(
                "answer",
                Some(Usage {
                    input: 900,
                    output: 100,
                }),
            ),
            user("second"),
            assistant("later", None),
        ]);

        assert_eq!(
            estimated_tokens(&req),
            1_000 + tokens_of("second".len()) + tokens_of("later".len()),
            "the counted reply plus every message after it"
        );
    }

    #[test]
    fn the_last_reply_that_reported_usage_wins() {
        let req = request(vec![
            assistant(
                "old",
                Some(Usage {
                    input: 10,
                    output: 10,
                }),
            ),
            assistant(
                "new",
                Some(Usage {
                    input: 500,
                    output: 20,
                }),
            ),
            user("next"),
        ]);

        assert_eq!(
            estimated_tokens(&req),
            520 + tokens_of("next".len()),
            "only the newest usage anchors the estimate"
        );
    }

    #[test]
    fn a_request_that_fits_and_one_token_over_the_window_are_told_apart() {
        let req = request(vec![assistant(
            "reply",
            Some(Usage {
                input: 1_000,
                output: 0,
            }),
        )]);

        assert_eq!(
            over_context(&req, 1_000),
            None,
            "exactly at the window fits"
        );
        let Some(failure) = over_context(&req, 999) else {
            panic!("one token over the window fails");
        };
        assert_eq!(
            failure,
            invalid_argument(
                v1::invalid_argument::Reason::ContextLimit,
                "estimated 1000 tokens exceed the model's 999-token context window".to_owned()
            ),
            "the failure names the estimate and the window"
        );
    }

    #[test]
    fn a_step_after_tool_results_estimates_the_results_it_appends() {
        let req = request(vec![
            user("run it"),
            assistant(
                "calling",
                Some(Usage {
                    input: 800,
                    output: 50,
                }),
            ),
            tool_result("tool output"),
        ]);

        assert_eq!(
            estimated_tokens(&req),
            850 + tokens_of("tool output".len()),
            "the tool result of the next step is estimated on top of the last usage"
        );
    }

    #[test]
    fn four_bytes_of_content_estimate_one_token() {
        let req = request(vec![user("abcd"), user("abcde")]);

        assert_eq!(
            estimated_tokens(&req),
            1 + 2,
            "every message rounds up on its own"
        );
    }
}
