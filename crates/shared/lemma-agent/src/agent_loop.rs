use chrono::{DateTime, Utc};
use uuid::Uuid;

use lemma_core::{ContentBlock, ToolCall};
use lemma_model::{Adapter, ModelRequest};
use lemma_session::{Message as StoredMessage, SessionService};
use lemma_tool::{CancelToken, ExecEnv};

use crate::history;
use crate::loop_error::LoopError;
use crate::persist;
use crate::session_event::SessionEventKind;
use crate::session_slot::{NextTurn, QueuedTurn, SessionSlot};
use crate::stream::{self, StepEnd};
use crate::tool_runtime::{ToolOutcome, ToolRuntime};

const SKIPPED_BY_STEER: &str = "Skipped due to user steering.";

enum ToolsStep<A> {
    Completed(Uuid),
    Steered {
        next_leaf: Uuid,
        steered: QueuedTurn<A>,
    },
}

#[derive(Debug)]
pub(crate) struct AgentLoop<E> {
    sessions: SessionService,
    tools: ToolRuntime<E>,
    session_id: Uuid,
    system_prompt: String,
}

impl<E: ExecEnv> AgentLoop<E> {
    pub(crate) fn new(
        sessions: SessionService,
        tools: ToolRuntime<E>,
        session_id: Uuid,
        system_prompt: String,
    ) -> Self {
        Self {
            sessions,
            tools,
            session_id,
            system_prompt,
        }
    }

    pub(crate) async fn run_session<A: Adapter>(
        &self,
        initial: QueuedTurn<A>,
        initial_parent_id: Option<Uuid>,
        slot: &SessionSlot<A>,
        cancel: &CancelToken,
    ) -> Result<(), LoopError> {
        let mut turn = initial;
        let mut parent_id = initial_parent_id;

        loop {
            let mut leaf_id = self.begin_turn(&turn, parent_id, slot).await?;
            let mut step: u32 = 0;
            let next_turn = loop {
                if cancel.is_cancelled() {
                    slot.finish_with_terminal(SessionEventKind::TurnAborted, Utc::now());
                    return Ok(());
                }
                let entries = self.sessions.all_messages(self.session_id).await?;
                let messages = lemma_session::build_context_path(&entries, leaf_id)?;
                let messages =
                    history::for_model(messages, turn.tool_calling, turn.thinking_enabled);
                let assistant_id = Uuid::new_v4();
                let assistant_at = Utc::now();
                slot.emit_at(
                    assistant_at,
                    SessionEventKind::StepStarted {
                        message_id: assistant_id,
                        parent_id: leaf_id,
                        provider_id: turn.provider_id,
                        model: turn.model.clone(),
                    },
                );
                let req = ModelRequest {
                    model: turn.model.clone(),
                    session_id: Some(self.session_id.to_string()),
                    step,
                    system_prompt: Some(self.system_prompt.clone()),
                    messages,
                    tools: self.tools.specs(turn.tool_calling, turn.local_web_search),
                    openai_chat: turn.requests.openai_chat.clone(),
                    openai_responses: turn.requests.openai_responses.clone(),
                };
                let mut outcome = stream::run_stream(
                    &turn.adapter,
                    req,
                    turn.tool_calling,
                    &|at, kind| slot.emit_at(at, kind),
                    cancel,
                )
                .await;
                let calls_tools = outcome.calls_tools(turn.tool_calling);
                if calls_tools {
                    outcome.finish_thinking(Utc::now());
                }
                let assistant_entry = persist::assistant(
                    assistant_id,
                    self.session_id,
                    leaf_id,
                    turn.provider_id,
                    &turn.model,
                    turn.api_format,
                    assistant_at,
                    &outcome,
                );
                self.append(assistant_entry).await?;
                leaf_id = assistant_id;

                match outcome.end {
                    StepEnd::Completed => {}
                    StepEnd::Failed(message) => {
                        slot.finish_with_terminal(
                            SessionEventKind::TurnError { message },
                            outcome.ended_at,
                        );
                        return Ok(());
                    }
                    StepEnd::Aborted => {
                        slot.finish_with_terminal(SessionEventKind::TurnAborted, outcome.ended_at);
                        return Ok(());
                    }
                }

                if calls_tools {
                    match self
                        .run_tools(leaf_id, &outcome.blocks, slot, cancel)
                        .await?
                    {
                        ToolsStep::Completed(next_leaf) => {
                            leaf_id = next_leaf;
                            step = step.saturating_add(1);
                            continue;
                        }
                        ToolsStep::Steered { next_leaf, steered } => {
                            parent_id = Some(next_leaf);
                            break steered;
                        }
                    }
                }

                match slot.finish_step() {
                    NextTurn::Continue(queued) => {
                        parent_id = Some(leaf_id);
                        break queued;
                    }
                    NextTurn::Finished => return Ok(()),
                }
            };
            turn = next_turn;
        }
    }

    async fn begin_turn<A>(
        &self,
        turn: &QueuedTurn<A>,
        parent_id: Option<Uuid>,
        slot: &SessionSlot<A>,
    ) -> Result<Uuid, LoopError> {
        let user_entry = persist::user(
            turn.user_message_id,
            self.session_id,
            parent_id,
            turn.content.clone(),
        );
        let user_at = user_entry.created_at;
        self.append(user_entry).await?;
        slot.emit_at(
            user_at,
            SessionEventKind::TurnStarted {
                message_id: turn.user_message_id,
                parent_id,
                content: turn.content.clone(),
                provider_id: turn.provider_id,
                model: turn.model.clone(),
            },
        );
        Ok(turn.user_message_id)
    }

    async fn run_tools<A: Send + Sync>(
        &self,
        assistant_id: Uuid,
        blocks: &[ContentBlock],
        slot: &SessionSlot<A>,
        cancel: &CancelToken,
    ) -> Result<ToolsStep<A>, LoopError> {
        let mut calls: Vec<(u32, &ToolCall)> = Vec::new();
        let mut visible_idx: u32 = 0;
        for block in blocks {
            if let ContentBlock::ToolCall(call) = block {
                calls.push((visible_idx, call));
            }
            if block.is_visible() {
                visible_idx = visible_idx.saturating_add(1);
            }
        }

        let mut leaf_id = assistant_id;
        for (pos, &(block_index, call)) in calls.iter().enumerate() {
            let started_at = Utc::now();
            emit_tool_started(slot, block_index, call, started_at);
            let outcome = self
                .tools
                .run(call, &|chunk| {
                    slot.emit_at(
                        Utc::now(),
                        SessionEventKind::ToolCallUpdated {
                            call_id: call.id.clone(),
                            output_delta: chunk.to_owned(),
                        },
                    );
                })
                .await;
            leaf_id = self
                .settle_tool_result(leaf_id, call, outcome, started_at, Utc::now(), slot)
                .await?;
            if cancel.is_cancelled() {
                return Ok(ToolsStep::Completed(leaf_id));
            }
            if let Some(steered) = slot.take_steer() {
                for &(rem_index, rem_call) in &calls[pos + 1..] {
                    let at = Utc::now();
                    emit_tool_started(slot, rem_index, rem_call, at);
                    let skipped = ToolOutcome::error(SKIPPED_BY_STEER.to_owned());
                    let next_leaf = self
                        .settle_tool_result(leaf_id, rem_call, skipped, at, at, slot)
                        .await?;
                    leaf_id = next_leaf;
                }
                slot.activate_steered(&steered);
                return Ok(ToolsStep::Steered {
                    next_leaf: leaf_id,
                    steered,
                });
            }
        }
        Ok(ToolsStep::Completed(leaf_id))
    }

    async fn settle_tool_result<A>(
        &self,
        parent_id: Uuid,
        call: &ToolCall,
        outcome: ToolOutcome,
        started_at: DateTime<Utc>,
        finished_at: DateTime<Utc>,
        slot: &SessionSlot<A>,
    ) -> Result<Uuid, LoopError> {
        let event_content = outcome.content.clone();
        let event_error = outcome.is_error;
        let event_details = outcome.details.clone();
        let result_msg = persist::tool_result(call, outcome, started_at, finished_at);
        let result_id = Uuid::new_v4();
        let entry = persist::settled(result_id, self.session_id, Some(parent_id), result_msg);
        self.append(entry).await?;
        slot.emit_at(
            finished_at,
            SessionEventKind::ToolCallFinished {
                call_id: call.id.clone(),
                content: event_content,
                is_error: event_error,
                details: event_details,
            },
        );
        Ok(result_id)
    }

    async fn append(&self, entry: StoredMessage) -> Result<(), LoopError> {
        let (session_id, id) = (entry.session_id, entry.id);
        self.sessions.append_message(entry).await?;
        self.sessions.update_leaf(session_id, id).await?;
        Ok(())
    }
}

fn emit_tool_started<A>(
    slot: &SessionSlot<A>,
    block_index: u32,
    call: &ToolCall,
    at: DateTime<Utc>,
) {
    slot.emit_at(
        at,
        SessionEventKind::ToolCallStarted {
            block_index,
            call_id: call.id.clone(),
            name: call.name.clone(),
            arguments: serde_json::to_string(&call.arguments).unwrap_or_default(),
        },
    );
}
