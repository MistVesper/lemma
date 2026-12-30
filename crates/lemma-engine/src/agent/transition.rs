#![deny(clippy::wildcard_enum_match_arm)]

mod draft;

use std::collections::VecDeque;
use std::sync::Arc;

use chrono::{DateTime, FixedOffset, Utc};
use lemma_core::{Failure, FailureReason, ToolCall};
use lemma_session::{BranchTarget, LoadedTree, Message as StoredMessage};
use lemma_workspace::CancelToken;
use uuid::Uuid;

use crate::agent::agent_error::AgentError;
use crate::agent::run::Run;
use crate::agent::send_input::InputDelivery;
use crate::agent::session_event::{EndedRun, SessionEventKind, TurnOutcome};
use crate::agent::stream::{StepEnd, StepOutcome};
use crate::agent::tool_runtime::ToolOutcome;
use crate::agent::turn::Turn;

use self::draft::Draft;

const SKIPPED_BY_STEER: &str = "Skipped due to user steering.";
const INTERRUPTED: &str = "the engine stopped before the turn finished";

/// A user input to start or queue.
#[derive(Debug)]
pub(crate) struct UserInput {
    pub(crate) turn: Arc<Turn>,
    pub(crate) delivery: InputDelivery,
    pub(crate) branch: BranchTarget,
    /// Directories the tools of the run this input starts work in.
    pub(crate) directories: Arc<[String]>,
    /// Id of the shell that runs the commands of the run this input starts.
    pub(crate) shell: &'static str,
    /// Token of the run this input starts when the session is idle.
    pub(crate) cancel: CancelToken,
}

/// What an active run reports back.
#[derive(Debug)]
pub(crate) enum Input {
    /// A model step ended.
    StepFinished {
        message_id: Uuid,
        started_at: DateTime<Utc>,
        outcome: StepOutcome,
    },
    /// A tool ended.
    ToolFinished {
        call: ToolCall,
        started_at: DateTime<Utc>,
        outcome: ToolOutcome,
    },
    /// The run was aborted before its next work started.
    Stopped,
    /// The run cannot continue.
    Failed(Failure),
}

/// What one input changes. The caller saves `messages` as one batch, then publishes the rest.
#[derive(Debug)]
pub(crate) struct Change {
    pub(crate) messages: Vec<Arc<StoredMessage>>,
    pub(crate) events: Vec<(DateTime<Utc>, SessionEventKind)>,
    pub(crate) after: RunAfter,
}

/// What a [`Change`] leaves of the run.
#[derive(Debug)]
pub(crate) enum RunAfter {
    /// The run goes on, with its turn or the next queued one.
    Active(Run),
    /// The change ended the run.
    Ended(EndedRun),
}

/// Starts a run on an idle session, or queues the input on `run`.
///
/// # Errors
///
/// [`AgentError::SessionBusy`] for a start or an explicit branch while a run is active, or
/// the reason `input.branch` cannot take a user message.
pub(crate) fn accept(
    tree: &LoadedTree,
    run: Option<&Run>,
    input: UserInput,
    now: DateTime<FixedOffset>,
    new_id: impl FnMut() -> Uuid,
) -> Result<Change, AgentError> {
    let mut draft = Draft::new(tree, now, new_id);
    let Some(run) = run else {
        draft.leaf_id = tree.resolve_branch_parent(input.branch)?;
        return Ok(draft.begin_turn(Run {
            turn: input.turn,
            steer: VecDeque::new(),
            follow_up: VecDeque::new(),
            directories: input.directories,
            shell: input.shell,
            cancel: input.cancel,
        }));
    };
    let mut run = run.clone();
    match (input.delivery, input.branch) {
        (InputDelivery::Steer, BranchTarget::ActiveLeaf) => run.steer.push_back(input.turn),
        (InputDelivery::FollowUp, BranchTarget::ActiveLeaf) => run.follow_up.push_back(input.turn),
        (InputDelivery::Start, _) | (_, BranchTarget::Root | BranchTarget::Message(_)) => {
            return Err(AgentError::SessionBusy);
        }
    }
    draft.queue_updated(&run, now.to_utc());
    Ok(draft.keep(run))
}

/// Empties the queue of `run`, whose work in flight still reports back.
pub(crate) fn abort(run: &Run, at: DateTime<Utc>) -> Change {
    let mut run = run.clone();
    let mut events = Vec::new();
    if run.has_queued() {
        run.clear_queue();
        let items = run.queued();
        events.push((at, SessionEventKind::QueueUpdated { items }));
    }
    Change {
        messages: Vec::new(),
        events,
        after: RunAfter::Active(run),
    }
}

/// Applies `input` to the active `run`; `now` is in the time zone of the host.
pub(crate) fn settle(
    tree: &LoadedTree,
    run: &Run,
    input: Input,
    now: DateTime<FixedOffset>,
    new_id: impl FnMut() -> Uuid,
) -> Change {
    let mut draft = Draft::new(tree, now, new_id);
    let at = now.to_utc();
    let mut next = run.clone();
    match input {
        Input::StepFinished {
            message_id,
            started_at,
            outcome,
        } => {
            let calls_tools = outcome.calls_tools(run.turn.plan.tool_calling);
            let (end, ended_at) = (outcome.end.clone(), outcome.ended_at);
            draft.reply(message_id, Some(&run.turn), outcome, started_at);
            match end {
                StepEnd::Failed(failure) => {
                    draft.finish(next, TurnOutcome::Error { failure }, ended_at)
                }
                StepEnd::Aborted => draft.finish(next, TurnOutcome::Aborted, ended_at),
                StepEnd::Completed if calls_tools => draft.keep(next),
                StepEnd::Completed if run.cancel.is_cancelled() => {
                    draft.finish(next, TurnOutcome::Done, at)
                }
                StepEnd::Completed => {
                    if let Some(turn) = next.steer.pop_front() {
                        draft.begin_queued_turn(Run { turn, ..next })
                    } else if let Some(turn) = next.follow_up.pop_front() {
                        draft.event(at, SessionEventKind::TurnDone);
                        draft.begin_queued_turn(Run { turn, ..next })
                    } else {
                        draft.finish(next, TurnOutcome::Done, at)
                    }
                }
            }
        }
        Input::ToolFinished {
            call,
            started_at,
            outcome,
        } => {
            draft.tool_result(&call, outcome, started_at);
            let steered = (!run.cancel.is_cancelled())
                .then(|| next.steer.pop_front())
                .flatten();
            match steered {
                Some(turn) => {
                    for (block_index, skipped) in tree.active_calls() {
                        if skipped.id != call.id {
                            draft.event(at, tool_call_started(block_index, skipped));
                            draft.unrun_call(skipped, SKIPPED_BY_STEER);
                        }
                    }
                    draft.begin_queued_turn(Run { turn, ..next })
                }
                None => draft.keep(next),
            }
        }
        Input::Stopped => {
            draft.close(Some(&run.turn), StepEnd::Aborted);
            draft.finish(next, TurnOutcome::Aborted, at)
        }
        Input::Failed(failure) => {
            draft.close(Some(&run.turn), StepEnd::Failed(failure.clone()));
            draft.finish(next, TurnOutcome::Error { failure }, at)
        }
    }
}

/// Messages that close a turn an earlier engine left open at the active leaf.
pub(crate) fn close_interrupted(
    tree: &LoadedTree,
    at: DateTime<Utc>,
    new_id: impl FnMut() -> Uuid,
) -> Vec<Arc<StoredMessage>> {
    if !tree.owes_reply() {
        return Vec::new();
    }
    let mut draft: Draft<'_, _> = Draft::new(tree, at.fixed_offset(), new_id);
    let interrupted = Failure::new(FailureReason::ReplyInterrupted, INTERRUPTED.to_owned());
    draft.close(None, StepEnd::Failed(interrupted));
    draft.messages
}

pub(crate) fn tool_call_started(block_index: u32, call: &ToolCall) -> SessionEventKind {
    SessionEventKind::ToolCallStarted {
        block_index,
        call_id: call.id.clone(),
        name: call.name.clone(),
        arguments: serde_json::to_string(&call.arguments).unwrap_or_default(),
    }
}

#[cfg(test)]
mod tests {
    use std::error::Error;
    use std::future;

    use chrono::TimeDelta;
    use lemma_ai::{ModelAdapter, resolve_turn_params};
    use lemma_core::{
        ApiFormat, ContentBlock, Message as CoreMessage, ModelCapabilities, StopReason,
        TextContent, TurnParams, WebSearchMode,
    };
    use lemma_session::{MessageStatus, Session as SessionMeta};
    use serde_json::json;

    use crate::agent::send_input::{QueueDelivery, QueuedInput};

    use super::*;

    type TestResult = Result<(), Box<dyn Error>>;

    const STARTED: i64 = 10;
    const ENDED: i64 = 20;
    const NOW: i64 = 30;

    struct Session {
        tree: LoadedTree,
        run: Option<Run>,
        directories: Vec<String>,
        shell: &'static str,
        now: DateTime<FixedOffset>,
        ids: u128,
    }

    impl Session {
        fn new() -> Self {
            let meta = SessionMeta {
                id: Uuid::from_u128(900),
                title: String::new(),
                leaf_id: None,
                directories: Vec::new(),
                updated_at: at(0),
            };
            Self {
                tree: LoadedTree::from_session(meta, Vec::new()),
                run: None,
                directories: vec!["/work".to_owned()],
                shell: "bash",
                now: at(NOW).fixed_offset(),
                ids: 9000,
            }
        }

        fn started() -> Result<Self, AgentError> {
            let mut session = Self::new();
            session.send(1, InputDelivery::Start)?;
            Ok(session)
        }

        fn accept(
            &mut self,
            number: u128,
            delivery: InputDelivery,
            branch: BranchTarget,
        ) -> Result<Change, AgentError> {
            let input = UserInput {
                turn: turn(number),
                delivery,
                branch,
                directories: self.directories.clone().into(),
                shell: self.shell,
                cancel: CancelToken::new(),
            };
            accept(&self.tree, self.run.as_ref(), input, self.now, Uuid::nil)
        }

        fn send(&mut self, number: u128, delivery: InputDelivery) -> Result<(), AgentError> {
            let change = self.accept(number, delivery, BranchTarget::ActiveLeaf)?;
            self.apply(change);
            Ok(())
        }

        fn settle(&mut self, input: Input) -> Result<Change, &'static str> {
            let run = self.run.as_ref().ok_or("no active run")?;
            let ids = &mut self.ids;
            Ok(settle(&self.tree, run, input, self.now, || next_id(ids)))
        }

        fn report(&mut self, input: Input) -> Result<(), &'static str> {
            let change = self.settle(input)?;
            self.apply(change);
            Ok(())
        }

        fn abort(&mut self) -> Result<Change, &'static str> {
            let run = self.run.as_ref().ok_or("no active run")?;
            run.cancel.cancel();
            Ok(abort(run, self.now.to_utc()))
        }

        fn close_interrupted(&mut self) -> Vec<Arc<StoredMessage>> {
            let ids = &mut self.ids;
            close_interrupted(&self.tree, at(NOW), || next_id(ids))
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
    }

    fn next_id(ids: &mut u128) -> Uuid {
        *ids += 1;
        Uuid::from_u128(*ids)
    }

    fn at(second: i64) -> DateTime<Utc> {
        DateTime::from_timestamp_nanos(second * 1_000_000_000)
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
            endpoint_id: format!("vendor-{number}:anthropic-messages"),
            model: format!("model-{number}"),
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

    fn call(id: &str) -> ToolCall {
        ToolCall::from_value(id, "shell", json!({}), None)
    }

    fn step(
        number: u128,
        end: StepEnd,
        stop_reason: StopReason,
        blocks: Vec<ContentBlock>,
    ) -> Input {
        Input::StepFinished {
            message_id: Uuid::from_u128(number),
            started_at: at(STARTED),
            outcome: StepOutcome {
                blocks,
                stop_reason,
                usage: None,
                end,
                ended_at: at(ENDED),
            },
        }
    }

    fn text_step(number: u128) -> Input {
        step(
            number,
            StepEnd::Completed,
            StopReason::Stop,
            vec![text("answer")],
        )
    }

    fn tool_step(number: u128, call_ids: &[&str]) -> Input {
        let blocks = call_ids
            .iter()
            .map(|id| ContentBlock::ToolCall(call(id)))
            .collect();
        step(number, StepEnd::Completed, StopReason::ToolUse, blocks)
    }

    fn tool_finished(call_id: &str) -> Input {
        Input::ToolFinished {
            call: call(call_id),
            started_at: at(STARTED),
            outcome: ToolOutcome {
                content: "ok".to_owned(),
                details: None,
                is_error: false,
            },
        }
    }

    fn failure() -> Failure {
        Failure::new(FailureReason::ProviderRejected, "rejected".to_owned())
    }

    /// Variant names of the events in `change`, in order.
    fn events(change: &Change) -> Vec<String> {
        change
            .events
            .iter()
            .map(|(_, kind)| {
                let debugged = format!("{kind:?}");
                debugged
                    .chars()
                    .take_while(|c| c.is_alphanumeric())
                    .collect()
            })
            .collect()
    }

    fn queue_updates(change: &Change) -> Vec<Vec<u128>> {
        change
            .events
            .iter()
            .filter_map(|(_, kind)| {
                let SessionEventKind::QueueUpdated { items } = kind else {
                    return None;
                };
                Some(items.iter().map(|item| item.message_id.as_u128()).collect())
            })
            .collect()
    }

    fn saved(messages: &[Arc<StoredMessage>]) -> Vec<(&'static str, MessageStatus)> {
        messages
            .iter()
            .map(|message| {
                let role = match message.body {
                    CoreMessage::User { .. } => "user",
                    CoreMessage::Assistant { .. } => "assistant",
                    CoreMessage::ToolResult { .. } => "tool",
                };
                (role, message.status)
            })
            .collect()
    }

    fn parents(messages: &[Arc<StoredMessage>]) -> Vec<Option<u128>> {
        messages
            .iter()
            .map(|message| message.parent_id.map(|id| id.as_u128()))
            .collect()
    }

    fn results(messages: &[Arc<StoredMessage>]) -> Vec<(&str, &str, bool)> {
        messages
            .iter()
            .filter_map(|message| match (&message.body, message.body.content()) {
                (
                    CoreMessage::ToolResult {
                        tool_call_id,
                        is_error,
                        ..
                    },
                    [ContentBlock::Text(text)],
                ) => Some((tool_call_id.as_str(), text.text.as_str(), *is_error)),
                _ => None,
            })
            .collect()
    }

    /// The message `change` leaves the run working on and those queued behind it.
    fn active(change: &Change) -> Option<(u128, Vec<u128>)> {
        let RunAfter::Active(run) = &change.after else {
            return None;
        };
        let queued = run.queued();
        let queued = queued.iter().map(|item| item.message_id.as_u128());
        Some((run.turn.message_id.as_u128(), queued.collect()))
    }

    /// How and when `change` ended the run.
    fn ended(change: &Change) -> Option<(&TurnOutcome, DateTime<Utc>)> {
        match &change.after {
            RunAfter::Active(_) => None,
            RunAfter::Ended(run) => Some((&run.outcome, run.ended_at)),
        }
    }

    /// The directories and the date recorded with the user message that ends `change`.
    fn recorded(change: &Change) -> Option<(&str, &str)> {
        let values = &change.messages.last()?.context_update.as_ref()?.values;
        Some((values.get("directories")?, values.get("current_date")?))
    }

    #[test]
    fn the_context_is_recorded_at_the_first_turn_and_when_it_has_changed() -> TestResult {
        let mut session = Session::new();

        let first = session.accept(1, InputDelivery::Start, BranchTarget::ActiveLeaf)?;
        assert_eq!(recorded(&first), Some(("/work", "1970-01-01")));
        session.apply(first);
        session.report(text_step(11))?;

        let same = session.accept(2, InputDelivery::Start, BranchTarget::ActiveLeaf)?;
        assert_eq!(recorded(&same), None);

        session.now += TimeDelta::days(1);
        let next_day = session.accept(2, InputDelivery::Start, BranchTarget::ActiveLeaf)?;
        assert_eq!(recorded(&next_day), Some(("/work", "1970-01-02")));
        session.apply(next_day);
        session.report(text_step(12))?;

        session.shell = "zsh";
        let other_shell = session.accept(3, InputDelivery::Start, BranchTarget::ActiveLeaf)?;
        let update = other_shell.messages[0].context_update.as_ref();
        assert_eq!(update.ok_or("no context")?.values["shell"], "zsh");
        Ok(())
    }

    #[test]
    fn a_branch_compares_with_the_context_recorded_before_it() -> TestResult {
        let mut session = Session::started()?;
        session.report(text_step(11))?;
        session.directories = vec!["/other".to_owned()];
        session.send(2, InputDelivery::Start)?;
        session.report(text_step(12))?;
        let first_reply = BranchTarget::Message(Uuid::from_u128(11));

        let at_leaf = session.accept(3, InputDelivery::Start, BranchTarget::ActiveLeaf)?;
        let at_first_reply = session.accept(3, InputDelivery::Start, first_reply)?;
        let at_root = session.accept(3, InputDelivery::Start, BranchTarget::Root)?;
        session.directories = vec!["/work".to_owned()];
        let bound_back = session.accept(3, InputDelivery::Start, first_reply)?;

        let changed = Some(("/other", "1970-01-01"));
        assert_eq!(recorded(&at_leaf), None);
        assert_eq!(recorded(&at_first_reply), changed);
        assert_eq!(recorded(&at_root), changed);
        assert_eq!(recorded(&bound_back), None);
        Ok(())
    }

    #[test]
    fn a_queued_turn_records_the_directories_of_its_run_and_the_date_it_starts() -> TestResult {
        let mut session = Session::started()?;
        session.directories = vec!["/other".to_owned()];
        session.send(2, InputDelivery::FollowUp)?;

        let same_day = session.settle(text_step(11))?;
        session.now += TimeDelta::days(1);
        let next_day = session.settle(text_step(11))?;

        assert_eq!(recorded(&same_day), None);
        assert_eq!(recorded(&next_day), Some(("/work", "1970-01-02")));
        Ok(())
    }

    fn two_finished_turns() -> Result<Session, Box<dyn Error>> {
        let mut session = Session::started()?;
        session.report(text_step(11))?;
        session.send(2, InputDelivery::Start)?;
        session.report(text_step(12))?;
        Ok(session)
    }

    #[test]
    fn an_input_on_an_idle_session_starts_a_turn_at_the_root() -> TestResult {
        let change = Session::new().accept(1, InputDelivery::Start, BranchTarget::ActiveLeaf)?;

        assert_eq!(events(&change), ["TurnStarted", "MessageSettled"]);
        assert_eq!(saved(&change.messages), [("user", MessageStatus::Done)]);
        assert_eq!(parents(&change.messages), [None]);
        assert_eq!(active(&change), Some((1, vec![])));
        Ok(())
    }

    #[test]
    fn a_root_branch_starts_the_turn_at_the_root() -> TestResult {
        let mut session = two_finished_turns()?;

        let change = session.accept(3, InputDelivery::Start, BranchTarget::Root)?;

        assert_eq!(parents(&change.messages), [None]);
        Ok(())
    }

    #[test]
    fn a_message_branch_starts_the_turn_under_that_message() -> TestResult {
        let mut session = two_finished_turns()?;
        let branch = BranchTarget::Message(Uuid::from_u128(11));

        let change = session.accept(3, InputDelivery::Start, branch)?;

        assert_eq!(parents(&change.messages), [Some(11)]);
        Ok(())
    }

    #[test]
    fn a_branch_at_a_user_message_is_refused() -> TestResult {
        let mut session = two_finished_turns()?;
        let branch = BranchTarget::Message(Uuid::from_u128(2));

        let refused = session.accept(3, InputDelivery::Start, branch);

        assert!(
            matches!(refused, Err(AgentError::InvalidBranchPoint)),
            "{refused:?}"
        );
        Ok(())
    }

    #[test]
    fn a_branch_at_an_unknown_message_is_refused() -> TestResult {
        let mut session = two_finished_turns()?;
        let branch = BranchTarget::Message(Uuid::from_u128(404));

        let refused = session.accept(3, InputDelivery::Start, branch);

        assert!(
            matches!(refused, Err(AgentError::MessageNotFound)),
            "{refused:?}"
        );
        Ok(())
    }

    #[test]
    fn a_start_input_during_a_run_is_busy() -> TestResult {
        let mut session = Session::started()?;

        let refused = session.accept(2, InputDelivery::Start, BranchTarget::ActiveLeaf);

        assert!(
            matches!(refused, Err(AgentError::SessionBusy)),
            "{refused:?}"
        );
        Ok(())
    }

    #[test]
    fn a_queued_input_with_an_explicit_branch_is_busy() -> TestResult {
        let mut session = Session::started()?;
        session.report(tool_step(11, &["c1"]))?;
        let branches = [
            BranchTarget::Root,
            BranchTarget::Message(Uuid::from_u128(1)),
        ];

        for delivery in [InputDelivery::Steer, InputDelivery::FollowUp] {
            for branch in branches {
                let refused = session.accept(2, delivery, branch);

                assert!(
                    matches!(refused, Err(AgentError::SessionBusy)),
                    "{delivery:?} at {branch:?}: {refused:?}"
                );
            }
        }
        Ok(())
    }

    #[test]
    fn queued_inputs_list_steers_before_follow_ups_in_arrival_order() -> TestResult {
        let mut session = Session::started()?;
        session.send(2, InputDelivery::FollowUp)?;
        session.send(3, InputDelivery::Steer)?;
        session.send(4, InputDelivery::FollowUp)?;

        let change = session.accept(5, InputDelivery::Steer, BranchTarget::ActiveLeaf)?;

        assert!(change.messages.is_empty(), "queued inputs are not saved");
        let queued = |number: u128, delivery| QueuedInput {
            message_id: Uuid::from_u128(number),
            content: format!("input {number}"),
            endpoint_id: format!("vendor-{number}:anthropic-messages"),
            model: format!("model-{number}"),
            delivery,
        };
        let items = vec![
            queued(3, QueueDelivery::Steer),
            queued(5, QueueDelivery::Steer),
            queued(2, QueueDelivery::FollowUp),
            queued(4, QueueDelivery::FollowUp),
        ];
        assert_eq!(
            change.events,
            [(at(NOW), SessionEventKind::QueueUpdated { items })]
        );
        assert_eq!(active(&change), Some((1, vec![3, 5, 2, 4])));
        Ok(())
    }

    #[test]
    fn a_step_with_tool_calls_saves_only_the_reply_and_keeps_the_queue() -> TestResult {
        let mut session = Session::started()?;
        session.send(2, InputDelivery::Steer)?;

        let change = session.settle(tool_step(11, &["c1"]))?;

        assert_eq!(events(&change), ["MessageSettled"]);
        assert_eq!(
            saved(&change.messages),
            [("assistant", MessageStatus::Done)]
        );
        assert_eq!(parents(&change.messages), [Some(1)]);
        assert_eq!(active(&change), Some((1, vec![2])));
        Ok(())
    }

    #[test]
    fn a_text_step_with_an_empty_queue_ends_the_run() -> TestResult {
        let mut session = Session::started()?;

        let change = session.settle(text_step(11))?;

        assert_eq!(events(&change), ["MessageSettled", "TurnDone"]);
        assert_eq!(
            saved(&change.messages),
            [("assistant", MessageStatus::Done)]
        );
        assert_eq!(parents(&change.messages), [Some(1)]);
        assert_eq!(ended(&change), Some((&TurnOutcome::Done, at(NOW))));
        Ok(())
    }

    #[test]
    fn a_text_step_starts_the_queued_steer_without_ending_the_turn() -> TestResult {
        let mut session = Session::started()?;
        session.send(2, InputDelivery::Steer)?;

        let change = session.settle(text_step(11))?;

        assert_eq!(
            events(&change),
            [
                "MessageSettled",
                "QueueUpdated",
                "TurnStarted",
                "MessageSettled"
            ]
        );
        assert_eq!(
            saved(&change.messages),
            [
                ("assistant", MessageStatus::Done),
                ("user", MessageStatus::Done)
            ]
        );
        assert_eq!(parents(&change.messages), [Some(1), Some(11)]);
        assert_eq!(active(&change), Some((2, vec![])));
        let RunAfter::Active(Run { turn: active, .. }) = change.after else {
            return Err("run ended".into());
        };
        assert_eq!(active.endpoint_id, "vendor-2:anthropic-messages");
        assert_eq!(active.model, "model-2");
        Ok(())
    }

    #[test]
    fn a_text_step_ends_the_turn_before_starting_the_queued_follow_up() -> TestResult {
        let mut session = Session::started()?;
        session.send(2, InputDelivery::FollowUp)?;

        let change = session.settle(text_step(11))?;

        assert_eq!(
            events(&change),
            [
                "MessageSettled",
                "TurnDone",
                "QueueUpdated",
                "TurnStarted",
                "MessageSettled"
            ]
        );
        assert_eq!(
            saved(&change.messages),
            [
                ("assistant", MessageStatus::Done),
                ("user", MessageStatus::Done)
            ]
        );
        assert_eq!(parents(&change.messages), [Some(1), Some(11)]);
        assert_eq!(active(&change), Some((2, vec![])));
        Ok(())
    }

    #[test]
    fn a_failed_step_keeps_its_partial_reply_and_drops_the_queue() -> TestResult {
        let mut session = Session::started()?;
        session.send(2, InputDelivery::Steer)?;
        let failed = StepEnd::Failed(failure());

        let change = session.settle(step(11, failed, StopReason::Stop, vec![text("partial")]))?;

        assert_eq!(
            events(&change),
            ["MessageSettled", "QueueUpdated", "TurnError"]
        );
        assert_eq!(queue_updates(&change), [Vec::<u128>::new()]);
        assert_eq!(
            saved(&change.messages),
            [("assistant", MessageStatus::Error)]
        );
        assert_eq!(parents(&change.messages), [Some(1)]);
        assert_eq!(change.messages[0].body.content(), [text("partial")]);
        assert_eq!(change.messages[0].failure, Some(failure()));
        let outcome = TurnOutcome::Error { failure: failure() };
        assert_eq!(ended(&change), Some((&outcome, at(ENDED))));
        Ok(())
    }

    #[test]
    fn an_aborted_step_keeps_its_partial_reply_and_drops_the_queue() -> TestResult {
        let mut session = Session::started()?;
        session.send(2, InputDelivery::FollowUp)?;
        let blocks = vec![text("partial")];

        let change = session.settle(step(11, StepEnd::Aborted, StopReason::Aborted, blocks))?;

        assert_eq!(
            events(&change),
            ["MessageSettled", "QueueUpdated", "TurnAborted"]
        );
        assert_eq!(queue_updates(&change), [Vec::<u128>::new()]);
        assert_eq!(
            saved(&change.messages),
            [("assistant", MessageStatus::Aborted)]
        );
        assert_eq!(parents(&change.messages), [Some(1)]);
        assert_eq!(change.messages[0].body.content(), [text("partial")]);
        assert_eq!(ended(&change), Some((&TurnOutcome::Aborted, at(ENDED))));
        Ok(())
    }

    #[test]
    fn a_step_completing_after_an_abort_does_not_start_a_later_input() -> TestResult {
        let mut session = Session::started()?;
        let aborted = session.abort()?;
        session.apply(aborted);
        session.send(2, InputDelivery::Steer)?;

        let change = session.settle(text_step(11))?;

        assert_eq!(
            events(&change),
            ["MessageSettled", "QueueUpdated", "TurnDone"]
        );
        assert_eq!(
            saved(&change.messages),
            [("assistant", MessageStatus::Done)]
        );
        assert_eq!(ended(&change), Some((&TurnOutcome::Done, at(NOW))));
        Ok(())
    }

    #[test]
    fn a_finished_tool_with_calls_still_open_saves_only_its_result() -> TestResult {
        let mut session = Session::started()?;
        session.report(tool_step(11, &["c1", "c2"]))?;

        let change = session.settle(tool_finished("c1"))?;

        assert_eq!(events(&change), ["MessageSettled"]);
        assert_eq!(saved(&change.messages), [("tool", MessageStatus::Done)]);
        assert_eq!(results(&change.messages), [("c1", "ok", false)]);
        assert_eq!(parents(&change.messages), [Some(11)]);
        assert_eq!(active(&change), Some((1, vec![])));
        Ok(())
    }

    #[test]
    fn a_steer_skips_the_open_calls_and_starts_in_the_same_change() -> TestResult {
        let mut session = Session::started()?;
        session.report(tool_step(11, &["c1", "c2", "c3"]))?;
        session.send(2, InputDelivery::FollowUp)?;
        session.send(3, InputDelivery::Steer)?;

        let change = session.settle(tool_finished("c1"))?;

        assert_eq!(
            events(&change),
            [
                "MessageSettled",
                "ToolCallStarted",
                "MessageSettled",
                "ToolCallStarted",
                "MessageSettled",
                "QueueUpdated",
                "TurnStarted",
                "MessageSettled"
            ]
        );
        assert_eq!(
            saved(&change.messages),
            [
                ("tool", MessageStatus::Done),
                ("tool", MessageStatus::Done),
                ("tool", MessageStatus::Done),
                ("user", MessageStatus::Done)
            ]
        );
        assert_eq!(
            results(&change.messages),
            [
                ("c1", "ok", false),
                ("c2", "Skipped due to user steering.", true),
                ("c3", "Skipped due to user steering.", true)
            ]
        );
        assert_eq!(
            parents(&change.messages),
            [Some(11), Some(9001), Some(9002), Some(9003)]
        );
        assert_eq!(queue_updates(&change), [vec![2]]);
        assert_eq!(active(&change), Some((3, vec![2])));
        Ok(())
    }

    #[test]
    fn a_steer_queued_after_an_abort_does_not_start_when_the_tool_ends() -> TestResult {
        let mut session = Session::started()?;
        session.report(tool_step(11, &["c1", "c2"]))?;
        let aborted = session.abort()?;
        session.apply(aborted);
        session.send(2, InputDelivery::Steer)?;

        let change = session.settle(tool_finished("c1"))?;

        assert_eq!(events(&change), ["MessageSettled"]);
        assert_eq!(saved(&change.messages), [("tool", MessageStatus::Done)]);
        assert_eq!(active(&change), Some((1, vec![2])));
        Ok(())
    }

    #[test]
    fn an_abort_empties_both_queue_lanes_and_keeps_the_run() -> TestResult {
        let mut session = Session::started()?;
        session.send(2, InputDelivery::Steer)?;
        session.send(3, InputDelivery::FollowUp)?;

        let change = session.abort()?;

        assert_eq!(events(&change), ["QueueUpdated"]);
        assert_eq!(queue_updates(&change), [Vec::<u128>::new()]);
        assert!(change.messages.is_empty(), "an abort saves nothing");
        assert_eq!(active(&change), Some((1, vec![])));
        Ok(())
    }

    #[test]
    fn an_abort_with_nothing_queued_publishes_nothing() -> TestResult {
        let mut session = Session::started()?;

        let change = session.abort()?;

        assert_eq!(events(&change), [""; 0]);
        assert!(change.messages.is_empty(), "an abort saves nothing");
        assert_eq!(active(&change), Some((1, vec![])));
        Ok(())
    }

    #[test]
    fn a_stopped_run_cancels_open_calls_and_saves_an_aborted_reply() -> TestResult {
        let mut session = Session::started()?;
        session.report(tool_step(11, &["c1", "c2"]))?;
        let aborted = session.abort()?;
        session.apply(aborted);

        let change = session.settle(Input::Stopped)?;

        assert_eq!(
            events(&change),
            [
                "MessageSettled",
                "MessageSettled",
                "MessageSettled",
                "TurnAborted"
            ]
        );
        assert_eq!(
            saved(&change.messages),
            [
                ("tool", MessageStatus::Done),
                ("tool", MessageStatus::Done),
                ("assistant", MessageStatus::Aborted)
            ]
        );
        assert_eq!(
            results(&change.messages),
            [("c1", "Cancelled.", true), ("c2", "Cancelled.", true)]
        );
        assert_eq!(
            parents(&change.messages),
            [Some(11), Some(9001), Some(9002)]
        );
        let reply = change.messages.last().ok_or("no reply")?;
        assert_eq!(
            reply.endpoint_id.as_deref(),
            Some("vendor-1:anthropic-messages")
        );
        assert_eq!(reply.model.as_deref(), Some("model-1"));
        assert_eq!(reply.api_format, Some(ApiFormat::AnthropicMessages));
        assert_eq!(ended(&change), Some((&TurnOutcome::Aborted, at(NOW))));
        Ok(())
    }

    #[test]
    fn a_failed_run_cancels_open_calls_and_saves_a_failed_reply() -> TestResult {
        let mut session = Session::started()?;
        session.report(tool_step(11, &["c1", "c2"]))?;

        let change = session.settle(Input::Failed(failure()))?;

        assert_eq!(
            events(&change),
            [
                "MessageSettled",
                "MessageSettled",
                "MessageSettled",
                "TurnError"
            ]
        );
        assert_eq!(
            saved(&change.messages),
            [
                ("tool", MessageStatus::Done),
                ("tool", MessageStatus::Done),
                ("assistant", MessageStatus::Error)
            ]
        );
        assert_eq!(
            results(&change.messages),
            [("c1", "Cancelled.", true), ("c2", "Cancelled.", true)]
        );
        assert_eq!(
            parents(&change.messages),
            [Some(11), Some(9001), Some(9002)]
        );
        let reply = change.messages.last().ok_or("no reply")?;
        assert_eq!(reply.failure, Some(failure()));
        let outcome = TurnOutcome::Error { failure: failure() };
        assert_eq!(ended(&change), Some((&outcome, at(NOW))));
        Ok(())
    }

    #[test]
    fn a_failure_after_a_finished_reply_still_saves_a_failed_reply() -> TestResult {
        let mut session = Session::started()?;
        let run = session.run.clone();
        session.report(text_step(11))?;
        session.run = run;

        let change = session.settle(Input::Failed(failure()))?;

        assert_eq!(events(&change), ["MessageSettled", "TurnError"]);
        assert_eq!(
            saved(&change.messages),
            [("assistant", MessageStatus::Error)]
        );
        assert_eq!(parents(&change.messages), [Some(11)]);
        assert_eq!(change.messages[0].failure, Some(failure()));
        Ok(())
    }

    fn assert_interrupted_reply(records: &[Arc<StoredMessage>]) -> TestResult {
        let reply = records.last().ok_or("no closing records")?;
        assert_eq!(
            reply.failure.as_ref().map(|failure| &failure.reason),
            Some(&FailureReason::ReplyInterrupted)
        );
        assert_eq!(reply.endpoint_id, None);
        assert_eq!(reply.model, None);
        Ok(())
    }

    #[test]
    fn an_unanswered_input_is_closed_with_an_interrupted_reply() -> TestResult {
        let mut session = Session::started()?;

        let records = session.close_interrupted();

        assert_eq!(saved(&records), [("assistant", MessageStatus::Error)]);
        assert_eq!(parents(&records), [Some(1)]);
        assert_interrupted_reply(&records)
    }

    #[test]
    fn a_partly_answered_step_cancels_the_rest_before_the_interrupted_reply() -> TestResult {
        let mut session = Session::started()?;
        session.report(tool_step(11, &["c1", "c2"]))?;
        session.report(tool_finished("c1"))?;

        let records = session.close_interrupted();

        assert_eq!(
            saved(&records),
            [
                ("tool", MessageStatus::Done),
                ("assistant", MessageStatus::Error)
            ]
        );
        assert_eq!(results(&records), [("c2", "Cancelled.", true)]);
        assert_eq!(parents(&records), [Some(9001), Some(9002)]);
        assert_interrupted_reply(&records)
    }

    #[test]
    fn a_fully_answered_step_is_closed_with_an_interrupted_reply() -> TestResult {
        let mut session = Session::started()?;
        session.report(tool_step(11, &["c1"]))?;
        session.report(tool_finished("c1"))?;

        let records = session.close_interrupted();

        assert_eq!(saved(&records), [("assistant", MessageStatus::Error)]);
        assert_eq!(parents(&records), [Some(9001)]);
        assert_interrupted_reply(&records)
    }

    #[test]
    fn a_finished_turn_needs_no_closing_records() -> TestResult {
        let mut session = Session::started()?;
        session.report(text_step(11))?;

        assert_eq!(saved(&session.close_interrupted()), []);
        Ok(())
    }

    #[test]
    fn an_aborted_turn_needs_no_closing_records() -> TestResult {
        let mut session = Session::started()?;
        let blocks = vec![ContentBlock::ToolCall(call("c1"))];
        session.report(step(11, StepEnd::Aborted, StopReason::Aborted, blocks))?;

        assert_eq!(saved(&session.close_interrupted()), []);
        Ok(())
    }

    #[test]
    fn an_empty_session_needs_no_closing_records() {
        assert_eq!(saved(&Session::new().close_interrupted()), []);
    }
}
