use std::collections::VecDeque;

use chrono::{DateTime, Utc};
use lemma_core::{Message, ToolSpec};
use lemma_model::{
    AnthropicRequest, ApiFormat, GeminiRequest, ModelRequest, OpenaiChatRequest,
    OpenaiResponsesRequest,
};
use lemma_tool::CancelToken;
use tokio::sync::{Mutex, watch};
use uuid::Uuid;

use crate::send_input::{InputDisposition, QueueDelivery, QueuedInput, SendInputResult};
use crate::session_event::{SessionEvent, SessionEventKind};
use crate::tool_runtime::WebToolFilter;

#[derive(Debug)]
pub(crate) struct TurnRequests {
    pub(crate) openai_chat: OpenaiChatRequest,
    pub(crate) openai_responses: OpenaiResponsesRequest,
    pub(crate) anthropic: AnthropicRequest,
    pub(crate) gemini: GeminiRequest,
}

#[derive(Debug)]
pub(crate) struct QueuedTurn<A> {
    pub(crate) user_message_id: Uuid,
    pub(crate) content: String,
    pub(crate) provider_id: Uuid,
    pub(crate) model: String,
    pub(crate) delivery: QueueDelivery,
    pub(crate) adapter: A,
    pub(crate) api_format: ApiFormat,
    pub(crate) tool_calling: bool,
    pub(crate) thinking_enabled: bool,
    pub(crate) web_tools: WebToolFilter,
    pub(crate) requests: Box<TurnRequests>,
}

impl<A> QueuedTurn<A> {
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
            openai_chat: self.requests.openai_chat.clone(),
            openai_responses: self.requests.openai_responses.clone(),
            anthropic: self.requests.anthropic.clone(),
            gemini: self.requests.gemini.clone(),
        }
    }
}

pub(crate) enum NextTurn<A> {
    Continue(QueuedTurn<A>),
    Finished,
}

#[derive(Debug)]
pub(crate) struct SlotState<A> {
    next_seq: u64,
    pub(crate) running: bool,
    pub(crate) active_message_id: Option<Uuid>,
    current_api_format: Option<ApiFormat>,
    cancel: CancelToken,
    pub(crate) events: Vec<SessionEvent>,
    steer: VecDeque<QueuedTurn<A>>,
    follow_up: VecDeque<QueuedTurn<A>>,
    queue_advertised: bool,
}

impl<A> Default for SlotState<A> {
    fn default() -> Self {
        Self {
            next_seq: 1,
            running: false,
            active_message_id: None,
            current_api_format: None,
            cancel: CancelToken::new(),
            events: Vec::new(),
            steer: VecDeque::new(),
            follow_up: VecDeque::new(),
            queue_advertised: false,
        }
    }
}

impl<A> SlotState<A> {
    fn push_event(&mut self, occurred_at: DateTime<Utc>, kind: SessionEventKind) {
        if let SessionEventKind::QueueUpdated { items } = &kind {
            self.queue_advertised = !items.is_empty();
        }
        let seq = self.next_seq;
        self.next_seq += 1;
        self.events.push(SessionEvent {
            seq,
            occurred_at,
            kind,
        });
    }

    fn queue_snapshot(&self) -> Vec<QueuedInput> {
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

    fn activate_next(&mut self, turn: &QueuedTurn<A>, now: DateTime<Utc>) {
        self.active_message_id = Some(turn.user_message_id);
        self.current_api_format = Some(turn.api_format);
        let items = self.queue_snapshot();
        self.push_event(now, SessionEventKind::QueueUpdated { items });
    }
}

#[derive(Debug)]
pub(crate) struct SessionSlot<A> {
    pub(crate) input_lock: Mutex<()>,
    pub(crate) state: watch::Sender<SlotState<A>>,
}

impl<A> Default for SessionSlot<A> {
    fn default() -> Self {
        let (state, _) = watch::channel(SlotState::default());
        Self {
            input_lock: Mutex::new(()),
            state,
        }
    }
}

impl<A> SessionSlot<A> {
    pub(crate) fn is_running(&self) -> bool {
        self.state.borrow().running
    }

    pub(crate) fn start_run(
        &self,
        user_message_id: Uuid,
        api_format: ApiFormat,
        cancel: CancelToken,
    ) {
        self.state.send_modify(|state| {
            state.events.clear();
            state.steer.clear();
            state.follow_up.clear();
            state.queue_advertised = false;
            state.running = true;
            state.active_message_id = Some(user_message_id);
            state.current_api_format = Some(api_format);
            state.cancel = cancel;
        });
    }

    pub(crate) fn try_enqueue(
        &self,
        turn: QueuedTurn<A>,
    ) -> Result<SendInputResult, QueuedTurn<A>> {
        if !self.state.borrow().running {
            return Err(turn);
        }
        let message_id = turn.user_message_id;
        let mut disposition = InputDisposition::QueuedFollowUp;
        self.state.send_modify(|state| {
            state.current_api_format = Some(turn.api_format);
            disposition = match turn.delivery {
                QueueDelivery::Steer => {
                    state.steer.push_back(turn);
                    InputDisposition::QueuedSteer
                }
                QueueDelivery::FollowUp => {
                    state.follow_up.push_back(turn);
                    InputDisposition::QueuedFollowUp
                }
            };
            let items = state.queue_snapshot();
            state.push_event(Utc::now(), SessionEventKind::QueueUpdated { items });
        });
        Ok(SendInputResult {
            message_id,
            disposition,
        })
    }

    pub(crate) fn emit_at(&self, at: DateTime<Utc>, kind: SessionEventKind) {
        self.state.send_modify(|state| state.push_event(at, kind));
    }

    pub(crate) fn take_steer(&self) -> Option<QueuedTurn<A>> {
        let mut popped = None;
        self.state.send_if_modified(|state| {
            popped = state.steer.pop_front();
            false
        });
        popped
    }

    pub(crate) fn activate_steered(&self, turn: &QueuedTurn<A>) {
        self.state
            .send_modify(|state| state.activate_next(turn, Utc::now()));
    }

    pub(crate) fn finish_step(&self) -> NextTurn<A> {
        let mut next = NextTurn::Finished;
        self.state.send_modify(|state| {
            let now = Utc::now();
            if let Some(steered) = state.steer.pop_front() {
                state.activate_next(&steered, now);
                next = NextTurn::Continue(steered);
                return;
            }
            state.push_event(now, SessionEventKind::TurnDone);
            if let Some(follow) = state.follow_up.pop_front() {
                state.activate_next(&follow, now);
                next = NextTurn::Continue(follow);
            } else {
                state.active_message_id = None;
                state.running = false;
            }
        });
        next
    }

    pub(crate) fn finish_with_terminal(&self, kind: SessionEventKind, at: DateTime<Utc>) {
        self.state.send_modify(|state| {
            if state.queue_advertised || !state.steer.is_empty() || !state.follow_up.is_empty() {
                state.steer.clear();
                state.follow_up.clear();
                state.push_event(at, SessionEventKind::QueueUpdated { items: Vec::new() });
            }
            state.push_event(at, kind);
            state.active_message_id = None;
            state.running = false;
        });
    }

    pub(crate) fn abort(&self) {
        self.state.send_if_modified(|state| {
            if !state.running {
                return false;
            }
            state.cancel.cancel();
            if state.steer.is_empty() && state.follow_up.is_empty() {
                return false;
            }
            state.steer.clear();
            state.follow_up.clear();
            state.push_event(
                Utc::now(),
                SessionEventKind::QueueUpdated { items: Vec::new() },
            );
            true
        });
    }
}
