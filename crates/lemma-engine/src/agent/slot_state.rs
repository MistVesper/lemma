use std::collections::VecDeque;

use chrono::{DateTime, Utc};
use lemma_core::{ApiFormat, Message, ModelRequest, ResolvedTurnPlan, ToolSpec};
use lemma_exec::tool::CancelToken;
use rand::RngExt;
use uuid::Uuid;

use crate::agent::send_input::{QueueDelivery, QueuedInput};
use crate::agent::session_event::{SessionEvent, SessionEventKind, TurnOutcome};
use crate::agent::tool_retention::ToolRetention;
use crate::agent::tool_runtime::WebToolFilter;

#[derive(Debug)]
pub(crate) struct QueuedTurn<A> {
    pub(crate) user_message_id: Uuid,
    pub(crate) content: String,
    pub(crate) provider_id: Uuid,
    pub(crate) model: String,
    pub(crate) delivery: QueueDelivery,
    pub(crate) adapter: A,
    pub(crate) api_format: ApiFormat,
    /// Context window in tokens of the bound model.
    pub(crate) context_window: u32,
    pub(crate) plan: Box<ResolvedTurnPlan>,
}

impl<A> QueuedTurn<A> {
    pub(crate) fn web_tools(&self) -> WebToolFilter {
        WebToolFilter {
            search: self.plan.local_web_search,
            fetch: self.plan.local_web_fetch,
        }
    }

    pub(crate) fn model_request(
        &self,
        session_id: Uuid,
        step: u32,
        system_prompt: &str,
        messages: Vec<Message>,
        tools: Vec<ToolSpec>,
    ) -> ModelRequest {
        ModelRequest {
            model: self.model.clone(),
            session_id: Some(session_id.to_string()),
            step,
            system_prompt: Some(system_prompt.to_owned()),
            messages,
            tools,
            capabilities: self.plan.capabilities,
            wire: self.plan.step_params.for_step(step),
        }
    }
}

pub(crate) enum NextTurn<A> {
    Continue(QueuedTurn<A>),
    Finished { retention_gen: u64 },
}

#[derive(Debug)]
pub(crate) struct SlotState<A> {
    pub(crate) epoch: u64,
    pub(crate) base_seq: u64,
    pub(crate) next_seq: u64,
    pub(crate) running: bool,
    pub(crate) deleted: bool,
    pub(crate) active_message_id: Option<Uuid>,
    pub(crate) last_outcome: Option<TurnOutcome>,
    pub(crate) retention_gen: u64,
    pub(crate) grace_expired: bool,
    pub(crate) cancel: CancelToken,
    pub(crate) events: Vec<SessionEvent>,
    retention: ToolRetention,
    pub(crate) steer: VecDeque<QueuedTurn<A>>,
    pub(crate) follow_up: VecDeque<QueuedTurn<A>>,
    pub(crate) queue_advertised: bool,
}

impl<A> Default for SlotState<A> {
    fn default() -> Self {
        let epoch = rand::rng().random::<u64>().max(1);
        Self {
            epoch,
            base_seq: 1,
            next_seq: 1,
            running: false,
            deleted: false,
            active_message_id: None,
            last_outcome: None,
            retention_gen: 0,
            grace_expired: false,
            cancel: CancelToken::new(),
            events: Vec::new(),
            retention: ToolRetention::default(),
            steer: VecDeque::new(),
            follow_up: VecDeque::new(),
            queue_advertised: false,
        }
    }
}

impl<A> SlotState<A> {
    pub(crate) fn clear_events(&mut self) {
        self.base_seq = self.next_seq;
        self.events.clear();
        self.retention.clear();
    }

    pub(crate) fn push_event(&mut self, occurred_at: DateTime<Utc>, kind: SessionEventKind) {
        if let SessionEventKind::QueueUpdated { items } = &kind {
            self.queue_advertised = !items.is_empty();
        }
        let idx = self.events.len();
        if let SessionEventKind::ToolCallUpdated {
            call_id,
            output_delta,
        } = &kind
        {
            self.retention.track(
                &mut self.events,
                self.base_seq,
                call_id,
                output_delta.len(),
                idx,
            );
        }
        let seq = self.next_seq;
        self.next_seq += 1;
        self.events.push(SessionEvent {
            seq,
            occurred_at,
            kind,
        });
    }

    pub(crate) fn register_watcher(&mut self, after_seq: u64) -> u64 {
        self.retention.register(self.base_seq, after_seq)
    }

    pub(crate) fn record_consumed(&mut self, watcher: u64, seq: u64) {
        self.retention
            .record(&mut self.events, self.base_seq, watcher, seq);
    }

    pub(crate) fn unregister_watcher(&mut self, watcher: u64) {
        self.retention
            .unregister(&mut self.events, self.base_seq, watcher);
    }

    pub(crate) fn is_lagging(&self, watcher: u64) -> bool {
        self.retention.is_lagging(watcher)
    }

    pub(crate) fn queue_snapshot(&self) -> Vec<QueuedInput> {
        self.steer
            .iter()
            .chain(self.follow_up.iter())
            .map(|item| QueuedInput {
                message_id: item.user_message_id,
                content: item.content.clone(),
                provider_id: item.provider_id,
                model: item.model.clone(),
                delivery: item.delivery,
            })
            .collect()
    }

    pub(crate) fn activate_next(&mut self, turn: &QueuedTurn<A>, now: DateTime<Utc>) {
        self.active_message_id = Some(turn.user_message_id);
        let items = self.queue_snapshot();
        self.push_event(now, SessionEventKind::QueueUpdated { items });
    }
}
