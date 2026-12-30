use std::sync::Arc;

use lemma_core::{Message as CoreMessage, ToolCall};
use lemma_session::{LoadedTree, Message as StoredMessage, SessionError};
use uuid::Uuid;

use crate::agent::run::Run;
use crate::agent::turn::Turn;

/// The next thing an active run does outside the session lock.
#[derive(Debug)]
pub(crate) enum Work {
    /// Ask the model for the reply that follows `parent_id`.
    Model {
        turn: Arc<Turn>,
        parent_id: Uuid,
        /// Steps of this turn that came before.
        step: u32,
        /// Messages from the root to `parent_id`.
        context: Vec<Arc<StoredMessage>>,
    },
    /// Run `call`, the first call of the last step without a result.
    Tool { block_index: u32, call: ToolCall },
}

/// Derives the next work of `run` from the active leaf, or `None` when no run is active.
///
/// # Errors
///
/// [`SessionError::Missing`] when a message above the leaf is absent from the tree.
pub(crate) fn next_work(
    tree: &LoadedTree,
    run: Option<&Run>,
) -> Result<Option<Work>, SessionError> {
    let Some((run, leaf)) = run.zip(tree.active_leaf()) else {
        return Ok(None);
    };
    if let Some(&(block_index, call)) = tree.open_calls(leaf).first() {
        let call = call.clone();
        return Ok(Some(Work::Tool { block_index, call }));
    }
    let context = tree.context_entries(leaf.id)?;
    let step = context
        .iter()
        .rev()
        .take_while(|message| !matches!(message.body, CoreMessage::User { .. }))
        .filter(|message| matches!(message.body, CoreMessage::Assistant { .. }))
        .count();
    Ok(Some(Work::Model {
        turn: Arc::clone(&run.turn),
        parent_id: leaf.id,
        step: u32::try_from(step).unwrap_or(u32::MAX),
        context,
    }))
}

#[cfg(test)]
mod tests {
    use std::collections::VecDeque;
    use std::error::Error;
    use std::future;

    use chrono::{DateTime, Utc};
    use lemma_ai::{ModelAdapter, resolve_turn_params};
    use lemma_core::{
        ApiFormat, ContentBlock, ModelCapabilities, StopReason, TextContent, ThinkingContent,
        ThinkingReplay, TurnParams, WebSearchMode,
    };
    use lemma_session::{BranchTarget, Session as SessionMeta};
    use lemma_workspace::CancelToken;
    use serde_json::json;

    use crate::agent::persist;
    use crate::agent::send_input::InputDelivery;
    use crate::agent::stream::{StepEnd, StepOutcome};
    use crate::agent::tool_runtime::ToolOutcome;
    use crate::agent::transition::{self, Change, Input, RunAfter, UserInput};

    use super::*;

    type TestResult = Result<(), Box<dyn Error>>;

    struct Session {
        tree: LoadedTree,
        run: Option<Run>,
        ids: u128,
    }

    impl Session {
        fn new(messages: Vec<StoredMessage>) -> Self {
            let meta = SessionMeta {
                id: Uuid::from_u128(900),
                title: String::new(),
                leaf_id: messages.last().map(|message| message.id),
                directories: Vec::new(),
                updated_at: now(),
            };
            Self {
                tree: LoadedTree::from_session(meta, messages),
                run: None,
                ids: 9000,
            }
        }

        fn send(
            &mut self,
            number: u128,
            delivery: InputDelivery,
            branch: BranchTarget,
        ) -> TestResult {
            let input = UserInput {
                turn: turn(number),
                delivery,
                branch,
                directories: Arc::default(),
                shell: "sh",
                cancel: CancelToken::new(),
            };
            let run = self.run.as_ref();
            let now = now().fixed_offset();
            let change = transition::accept(&self.tree, run, input, now, Uuid::new_v4)?;
            self.apply(change);
            Ok(())
        }

        fn start(&mut self, number: u128) -> TestResult {
            self.send(number, InputDelivery::Start, BranchTarget::ActiveLeaf)
        }

        fn report(&mut self, input: Input) -> TestResult {
            let run = self.run.as_ref().ok_or("no active run")?;
            let ids = &mut self.ids;
            let now = now().fixed_offset();
            let change = transition::settle(&self.tree, run, input, now, || next_id(ids));
            self.apply(change);
            Ok(())
        }

        fn apply(&mut self, change: Change) {
            for message in change.messages {
                self.tree.push(message);
            }
            self.run = match change.after {
                RunAfter::Active(run) => Some(run),
                RunAfter::Ended(_) => None,
            };
        }

        /// The next work, with messages named by number.
        fn next(&self) -> Result<String, SessionError> {
            Ok(match next_work(&self.tree, self.run.as_ref())? {
                None => "nothing".to_owned(),
                Some(Work::Tool { block_index, call }) => {
                    format!("tool {} at block {block_index}", call.id)
                }
                Some(Work::Model {
                    turn,
                    parent_id,
                    step,
                    context,
                }) => {
                    let path: Vec<_> = context.iter().map(|message| message.id.as_u128()).collect();
                    let (turn, parent) = (turn.message_id.as_u128(), parent_id.as_u128());
                    format!("model for {turn} after {parent}, step {step}, context {path:?}")
                }
            })
        }
    }

    fn next_id(ids: &mut u128) -> Uuid {
        *ids += 1;
        Uuid::from_u128(*ids)
    }

    fn now() -> DateTime<Utc> {
        DateTime::UNIX_EPOCH
    }

    fn turn(number: u128) -> Arc<Turn> {
        let capabilities = ModelCapabilities {
            tools: true,
            ..ModelCapabilities::default()
        };
        let plan = resolve_turn_params(
            ApiFormat::AnthropicMessages,
            capabilities,
            &[],
            &TurnParams::ModelDefaults,
            WebSearchMode::Tool,
        );
        Arc::new(Turn {
            message_id: Uuid::from_u128(number),
            content: format!("input {number}"),
            endpoint_id: "vendor:anthropic-messages".to_owned(),
            model: "model".to_owned(),
            adapter: ModelAdapter::scripted(|_| future::pending()),
            api_format: ApiFormat::AnthropicMessages,
            plan,
        })
    }

    fn text(content: &str) -> ContentBlock {
        ContentBlock::Text(TextContent {
            text: content.to_owned(),
        })
    }

    fn call(id: &str) -> ContentBlock {
        ContentBlock::ToolCall(ToolCall::from_value(id, "shell", json!({}), None))
    }

    fn step(number: u128, stop_reason: StopReason, blocks: Vec<ContentBlock>) -> Input {
        Input::StepFinished {
            message_id: Uuid::from_u128(number),
            started_at: now(),
            outcome: StepOutcome {
                blocks,
                stop_reason,
                usage: None,
                end: StepEnd::Completed,
                ended_at: now(),
            },
        }
    }

    fn text_step(number: u128) -> Input {
        step(number, StopReason::Stop, vec![text("answer")])
    }

    fn tool_finished(call_id: &str) -> Input {
        Input::ToolFinished {
            call: ToolCall::from_value(call_id, "shell", json!({}), None),
            started_at: now(),
            outcome: ToolOutcome {
                content: "ok".to_owned(),
                details: None,
                is_error: false,
            },
        }
    }

    #[test]
    fn a_session_without_a_run_has_no_work() -> TestResult {
        let mut session = Session::new(Vec::new());
        session.start(1)?;
        session.run = None;

        assert_eq!(session.next()?, "nothing");
        Ok(())
    }

    #[test]
    fn a_user_leaf_requests_the_first_step_with_the_path_of_its_branch() -> TestResult {
        let mut session = Session::new(Vec::new());
        session.start(1)?;
        session.report(text_step(11))?;
        session.start(2)?;
        session.report(text_step(12))?;
        let branch = BranchTarget::Message(Uuid::from_u128(11));
        session.send(3, InputDelivery::Start, branch)?;

        assert_eq!(
            session.next()?,
            "model for 3 after 3, step 0, context [1, 11, 3]"
        );
        Ok(())
    }

    #[test]
    fn open_calls_run_in_call_order_at_their_visible_block_index() -> TestResult {
        let mut session = Session::new(Vec::new());
        session.start(1)?;
        let encrypted = ContentBlock::Thinking(ThinkingContent {
            thinking: String::new(),
            replay: Some(ThinkingReplay::AnthropicRedacted {
                data: "opaque".to_owned(),
            }),
            started_at: None,
            finished_at: None,
        });
        let blocks = vec![text("running"), encrypted, call("c1"), call("c2")];
        session.report(step(11, StopReason::ToolUse, blocks))?;

        assert_eq!(session.next()?, "tool c1 at block 1");
        session.report(tool_finished("c1"))?;
        assert_eq!(session.next()?, "tool c2 at block 2");
        Ok(())
    }

    #[test]
    fn a_fully_answered_step_requests_the_next_step_after_the_last_result() -> TestResult {
        let mut session = Session::new(Vec::new());
        session.start(1)?;
        session.report(step(11, StopReason::ToolUse, vec![call("c1"), call("c2")]))?;
        session.report(tool_finished("c1"))?;
        session.report(tool_finished("c2"))?;

        assert_eq!(
            session.next()?,
            "model for 1 after 9002, step 1, context [1, 11, 9001, 9002]"
        );
        Ok(())
    }

    #[test]
    fn a_second_turn_counts_its_steps_from_zero() -> TestResult {
        let mut session = Session::new(Vec::new());
        session.start(1)?;
        session.report(step(11, StopReason::ToolUse, vec![call("c1")]))?;
        session.report(tool_finished("c1"))?;
        session.send(2, InputDelivery::FollowUp, BranchTarget::ActiveLeaf)?;
        session.report(text_step(12))?;

        assert_eq!(
            session.next()?,
            "model for 2 after 2, step 0, context [1, 11, 9001, 12, 2]"
        );
        Ok(())
    }

    #[test]
    fn a_missing_ancestor_is_an_error() {
        let orphan = persist::settled(
            Uuid::from_u128(1),
            Some(Uuid::from_u128(404)),
            persist::user("input".to_owned()),
            now(),
        );
        let mut session = Session::new(vec![orphan]);
        session.run = Some(Run {
            turn: turn(1),
            steer: VecDeque::new(),
            follow_up: VecDeque::new(),
            directories: Arc::default(),
            shell: "sh",
            cancel: CancelToken::new(),
        });

        let work = session.next();

        assert!(matches!(work, Err(SessionError::Missing(_))), "{work:?}");
    }
}
