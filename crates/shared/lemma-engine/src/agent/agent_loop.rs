use std::collections::HashSet;

use chrono::Utc;
use uuid::Uuid;

use crate::agent::step::Step;
use crate::agent::{LoopError, TurnEvent};
use crate::model::{Adapter, ApiFormat, ContentBlock, Message, ModelRequest, StopReason, TextContent};
use crate::session;
use crate::session::{LastModel, Message as StoredMessage, MessageStatus, SessionService};
use crate::tool::{CancelToken, LocalExecEnv, Tool};

/// One user message and where it goes.
#[derive(Debug)]
pub struct TurnInput {
    pub session_id: Uuid,
    pub user_message_id: Uuid,
    /// The message the user message continues; `None` starts a root branch.
    pub parent_id: Option<Uuid>,
    pub user_message: Message,
    /// Also recorded as the session's last model.
    pub model: LastModel,
    /// The format of this turn's assistant messages.
    pub api_format: ApiFormat,
    /// Whether the model receives tools and earlier tool calls.
    pub tool_calling: bool,
    /// Sent ahead of the history on every step.
    pub system_prompt: Option<String>,
}

/// Runs turns: assembles each step's context from the message tree, streams the model through its adapter, runs
/// the requested tool calls in `env`, and persists every message as it settles.
#[derive(Debug)]
pub struct AgentLoop<A> {
    sessions: SessionService,
    adapter: A,
    tools: Vec<Tool>,
    env: LocalExecEnv,
}

impl<A: Adapter> AgentLoop<A> {
    /// `tools` are offered to the model in this order.
    pub fn new(sessions: SessionService, adapter: A, tools: Vec<Tool>, env: LocalExecEnv) -> Self {
        Self { sessions, adapter, tools, env }
    }

    /// Appends the user message under `input.parent_id` and runs steps until one requests no tools, a stream fails,
    /// or `cancel` fires. Cancelling interrupts a model stream and stops before the next step; a running tool call
    /// completes first, and an environment holding the same token stops its running command.
    ///
    /// # Errors
    ///
    /// [`LoopError::NotFound`] when the session or a message on the context path is missing, [`LoopError::Model`]
    /// when a model stream fails, and [`LoopError::Store`] when the database fails.
    pub async fn run_turn<O: Fn(TurnEvent) + Sync>(
        &self,
        input: TurnInput,
        observer: &O,
        cancel: &CancelToken,
    ) -> Result<(), LoopError> {
        let (session_id, model) = (input.session_id, &input.model);
        if self.sessions.find(session_id).await?.is_none() {
            return Err(LoopError::NotFound(format!("session {session_id} not found")));
        }
        let user = stored(input.user_message_id, session_id, input.parent_id, input.user_message);
        let at = user.created_at;
        self.append(user).await?;
        observer(TurnEvent::UserAppended { id: input.user_message_id, parent_id: input.parent_id, at });
        self.sessions.update_last_model(session_id, model.clone()).await?;
        let tools: Vec<_> = if input.tool_calling { self.tools.iter().map(Tool::spec).collect() } else { Vec::new() };

        let mut leaf_id = input.user_message_id;
        loop {
            if cancel.is_cancelled() {
                observer(TurnEvent::TurnAborted { at: Utc::now() });
                return Ok(());
            }
            let path = session::build_context_path(&self.sessions.all_messages(session_id).await?, leaf_id)?;
            let assistant_id = Uuid::new_v4();
            let empty = ContentBlock::Text(TextContent { text: String::new() });
            let body = Message::Assistant { content: vec![empty], stop_reason: StopReason::Stop, usage: None };
            let placeholder = StoredMessage {
                status: MessageStatus::Streaming,
                provider_id: Some(model.provider_id),
                model: Some(model.model.clone()),
                api_format: Some(input.api_format),
                ..stored(assistant_id, session_id, Some(leaf_id), body)
            };
            let at = placeholder.created_at;
            self.append(placeholder).await?;
            observer(TurnEvent::AssistantStarted { id: assistant_id, parent_id: leaf_id, at });

            let request = ModelRequest {
                model: model.model.clone(),
                system_prompt: input.system_prompt.clone(),
                messages: model_messages(path, input.tool_calling),
                tools: tools.clone(),
            };
            let mut step = Step::run(&self.adapter, request, observer, cancel).await;
            let calls_tools = input.tool_calling
                && step.error.is_none()
                && step.stop_reason == StopReason::ToolUse
                && step.blocks.iter().any(|block| matches!(block, ContentBlock::ToolCall(_)));
            if !calls_tools {
                step.finish_thinking(step.ended_at);
            }
            self.sessions.update_message(assistant_id, step.update()).await?;
            if let Some(message) = step.error {
                observer(TurnEvent::TurnFailed { message: message.clone(), at: step.ended_at });
                return Err(LoopError::Model(message));
            }
            if step.aborted {
                observer(TurnEvent::TurnAborted { at: step.ended_at });
                return Ok(());
            }
            if !calls_tools {
                observer(TurnEvent::AssistantDone { at: step.ended_at });
                return Ok(());
            }
            leaf_id = self.run_tools(session_id, assistant_id, &mut step, observer).await?;
        }
    }

    /// Runs the step's tool calls in order, stores their timing, and appends their results below the step's
    /// message; returns the last result's id.
    async fn run_tools<O: Fn(TurnEvent) + Sync>(
        &self,
        session_id: Uuid,
        assistant_id: Uuid,
        step: &mut Step,
        observer: &O,
    ) -> Result<Uuid, LoopError> {
        step.finish_thinking(Utc::now());
        let mut results = Vec::new();
        for block in &mut step.blocks {
            let ContentBlock::ToolCall(call) = block else {
                continue;
            };
            let at = Utc::now();
            call.started_at = Some(at);
            let arguments = serde_json::to_string(&call.arguments).unwrap_or_default();
            observer(TurnEvent::ToolStarted { id: call.id.clone(), name: call.name.clone(), arguments, at });
            let (content, is_error) = match self.tools.iter().find(|tool| tool.name() == call.name) {
                Some(tool) => match tool.execute(call.arguments.clone(), &self.env).await {
                    Ok(value) => (format!("{value:#}"), false),
                    Err(error) => (error.to_string(), true),
                },
                None => (format!("tool not found: {}", call.name), true),
            };
            let at = Utc::now();
            call.finished_at = Some(at);
            observer(TurnEvent::ToolFinished { id: call.id.clone(), content: content.clone(), is_error, at });
            let content = vec![ContentBlock::Text(TextContent { text: content })];
            results.push(Message::ToolResult {
                tool_call_id: call.id.clone(),
                tool_name: call.name.clone(),
                content,
                is_error,
            });
        }
        self.sessions.update_message(assistant_id, step.update()).await?;
        let mut leaf_id = assistant_id;
        for result in results {
            let id = Uuid::new_v4();
            self.append(stored(id, session_id, Some(leaf_id), result)).await?;
            leaf_id = id;
        }
        Ok(leaf_id)
    }

    /// Stores `message` and makes it the session's leaf.
    async fn append(&self, message: StoredMessage) -> Result<(), LoopError> {
        let (session_id, id) = (message.session_id, message.id);
        self.sessions.append_message(message).await?;
        Ok(self.sessions.update_leaf(session_id, id).await?)
    }
}

fn stored(id: Uuid, session_id: Uuid, parent_id: Option<Uuid>, body: Message) -> StoredMessage {
    let now = Utc::now();
    StoredMessage {
        id,
        session_id,
        parent_id,
        body,
        status: MessageStatus::Done,
        error: None,
        provider_id: None,
        model: None,
        api_format: None,
        label: None,
        created_at: now,
        updated_at: now,
    }
}

/// The context path as the model sees it: tool calls without a result are left out, and so is every tool call and
/// result when `tool_calling` is off; an assistant message left without text or a tool call is dropped, as is a
/// thinking-only one when `tool_calling` is off.
fn model_messages(messages: Vec<Message>, tool_calling: bool) -> Vec<Message> {
    let answered: HashSet<String> = if tool_calling {
        messages
            .iter()
            .filter_map(|message| match message {
                Message::ToolResult { tool_call_id, .. } => Some(tool_call_id.clone()),
                Message::User { .. } | Message::Assistant { .. } => None,
            })
            .collect()
    } else {
        HashSet::new()
    };
    messages
        .into_iter()
        .filter_map(|message| match message {
            Message::Assistant { content, stop_reason, usage } => {
                let content: Vec<_> = content
                    .into_iter()
                    .filter(|block| match block {
                        ContentBlock::ToolCall(call) => tool_calling && answered.contains(&call.id),
                        ContentBlock::Text(_) | ContentBlock::Thinking(_) => true,
                    })
                    .collect();
                let keep = content.iter().any(|block| match block {
                    ContentBlock::Text(text) => !text.text.is_empty(),
                    ContentBlock::Thinking(_) => tool_calling,
                    ContentBlock::ToolCall(_) => true,
                });
                keep.then_some(Message::Assistant { content, stop_reason, usage })
            }
            tool @ Message::ToolResult { .. } => tool_calling.then_some(tool),
            user @ Message::User { .. } => Some(user),
        })
        .collect()
}
