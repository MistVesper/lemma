use std::collections::{HashMap, VecDeque};

use chrono::{DateTime, Utc};
use lemma_core::{ApiFormat, Message, ModelRequest, ResolvedTurnPlan, ToolSpec};
use lemma_exec::tool::CancelToken;
use rand::RngExt;
use uuid::Uuid;

use crate::agent::send_input::{QueueDelivery, QueuedInput};
use crate::agent::session_event::{SessionEvent, SessionEventKind, TurnOutcome};
use crate::agent::tool_runtime::WebToolFilter;

const TOOL_RETAIN_HALF_BYTES: usize = 32 * 1024;

#[derive(Debug)]
pub(crate) struct QueuedTurn<A> {
    pub(crate) user_message_id: Uuid,
    pub(crate) content: String,
    pub(crate) provider_id: Uuid,
    pub(crate) model: String,
    pub(crate) delivery: QueueDelivery,
    pub(crate) adapter: A,
    pub(crate) api_format: ApiFormat,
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

#[derive(Debug, Default)]
struct ToolOutputWindow {
    head_bytes: usize,
    tail_entries: VecDeque<(usize, usize)>,
    tail_bytes: usize,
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
    tool_windows: HashMap<String, ToolOutputWindow>,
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
            tool_windows: HashMap::new(),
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
        self.tool_windows.clear();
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
            self.track_tool_chunk(call_id, output_delta.len(), idx);
        }
        let seq = self.next_seq;
        self.next_seq += 1;
        self.events.push(SessionEvent {
            seq,
            occurred_at,
            kind,
        });
    }

    fn track_tool_chunk(&mut self, call_id: &str, chunk_len: usize, idx: usize) {
        let window = self.tool_windows.entry(call_id.to_owned()).or_default();
        if window.head_bytes < TOOL_RETAIN_HALF_BYTES {
            window.head_bytes += chunk_len;
            return;
        }
        window.tail_entries.push_back((idx, chunk_len));
        window.tail_bytes += chunk_len;
        while window.tail_entries.len() > 1
            && window.tail_bytes.saturating_sub(window.tail_entries[0].1) >= TOOL_RETAIN_HALF_BYTES
        {
            if let Some((evict_idx, evict_len)) = window.tail_entries.pop_front() {
                window.tail_bytes = window.tail_bytes.saturating_sub(evict_len);
                if let Some(ev) = self.events.get_mut(evict_idx) {
                    ev.kind = SessionEventKind::ToolCallUpdated {
                        call_id: String::new(),
                        output_delta: String::new(),
                    };
                }
            }
        }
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
