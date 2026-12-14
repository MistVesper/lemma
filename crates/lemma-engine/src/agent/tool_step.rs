use chrono::{DateTime, Utc};
use lemma_core::{Adapter, ContentBlock, ToolCall};
use lemma_exec::tool::{CancelToken, ExecEnv};
use uuid::Uuid;

use crate::agent::agent_loop::AgentLoop;
use crate::agent::loop_error::LoopError;
use crate::agent::persist;
use crate::agent::session_event::SessionEventKind;
use crate::agent::session_handle::SessionHandle;
use crate::agent::slot_state::QueuedTurn;
use crate::agent::tool_runtime::ToolOutcome;

const SKIPPED_BY_STEER: &str = "Skipped due to user steering.";

pub(super) enum ToolsStep<A> {
    Completed(Uuid),
    Steered {
        next_leaf: Uuid,
        steered: QueuedTurn<A>,
    },
}

impl<E: ExecEnv, A: Adapter + 'static> AgentLoop<E, A> {
    pub(super) async fn run_tools(
        &self,
        assistant_id: Uuid,
        blocks: &[ContentBlock],
        cancel: &CancelToken,
    ) -> Result<ToolsStep<A>, LoopError> {
        let calls = visible_tool_calls(blocks);

        let slot = &self.handle.slot;
        let mut leaf_id = assistant_id;
        for (pos, &(block_index, call)) in calls.iter().enumerate() {
            let started_at = Utc::now();
            emit_tool_started(&self.handle, block_index, call, started_at);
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
                .settle_tool_result(leaf_id, call, outcome, started_at, Utc::now())
                .await?;
            if cancel.is_cancelled() {
                return Ok(ToolsStep::Completed(leaf_id));
            }
            if let Some(steered) = slot.take_steer() {
                for &(rem_index, rem_call) in &calls[pos + 1..] {
                    let at = Utc::now();
                    emit_tool_started(&self.handle, rem_index, rem_call, at);
                    let skipped = ToolOutcome::error(SKIPPED_BY_STEER.to_owned());
                    leaf_id = self
                        .settle_tool_result(leaf_id, rem_call, skipped, at, at)
                        .await?;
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

    async fn settle_tool_result(
        &self,
        parent_id: Uuid,
        call: &ToolCall,
        outcome: ToolOutcome,
        started_at: DateTime<Utc>,
        finished_at: DateTime<Utc>,
    ) -> Result<Uuid, LoopError> {
        let result_msg = persist::tool_result(call, outcome, started_at, finished_at);
        let result_id = Uuid::new_v4();
        let mut entry = persist::settled(result_id, self.session_id, Some(parent_id), result_msg);
        entry.created_at = finished_at;
        let settled = self.handle.append_settled(&self.sessions, entry).await?;
        self.handle.slot.emit_at(
            finished_at,
            SessionEventKind::MessageSettled { message: settled },
        );
        Ok(result_id)
    }
}

fn visible_tool_calls(blocks: &[ContentBlock]) -> Vec<(u32, &ToolCall)> {
    let mut calls = Vec::new();
    let mut visible_idx: u32 = 0;
    for block in blocks {
        if let ContentBlock::ToolCall(call) = block {
            calls.push((visible_idx, call));
        }
        if block.is_visible() {
            visible_idx = visible_idx.saturating_add(1);
        }
    }
    calls
}

fn emit_tool_started<A>(
    handle: &SessionHandle<A>,
    block_index: u32,
    call: &ToolCall,
    at: DateTime<Utc>,
) {
    handle.slot.emit_at(
        at,
        SessionEventKind::ToolCallStarted {
            block_index,
            call_id: call.id.clone(),
            name: call.name.clone(),
            arguments: serde_json::to_string(&call.arguments).unwrap_or_default(),
        },
    );
}
