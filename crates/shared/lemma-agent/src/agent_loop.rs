use chrono::Utc;
use uuid::Uuid;

use lemma_core::{ContentBlock, Message, StopReason, TextContent};
use lemma_model::{Adapter, ApiFormat, ModelRequest};
use lemma_session::{LastModel, Message as StoredMessage, SessionService};
use lemma_tool::{CancelToken, ExecEnv};

use crate::history;
use crate::loop_error::LoopError;
use crate::persist;
use crate::stream::{self, StepEnd, StepOutcome};
use crate::tool_runtime::ToolRuntime;
use crate::turn_event::TurnEvent;

#[derive(Debug)]
pub(crate) struct TurnInput {
    pub(crate) session_id: Uuid,
    pub(crate) user_message_id: Uuid,
    pub(crate) parent_id: Option<Uuid>,
    pub(crate) content: String,
    pub(crate) model: LastModel,
    pub(crate) api_format: ApiFormat,
    pub(crate) tool_calling: bool,
    pub(crate) system_prompt: String,
}

#[derive(Debug)]
pub(crate) struct AgentLoop<A, E> {
    sessions: SessionService,
    adapter: A,
    tools: ToolRuntime<E>,
}

impl<A: Adapter, E: ExecEnv> AgentLoop<A, E> {
    pub(crate) fn new(sessions: SessionService, adapter: A, tools: ToolRuntime<E>) -> Self {
        Self {
            sessions,
            adapter,
            tools,
        }
    }

    pub(crate) async fn run_turn<O: Fn(TurnEvent) + Sync>(
        &self,
        input: TurnInput,
        observer: &O,
        cancel: &CancelToken,
    ) -> Result<(), LoopError> {
        let TurnInput {
            session_id,
            user_message_id,
            parent_id,
            content,
            model,
            api_format,
            tool_calling,
            system_prompt,
        } = input;

        let user_message = Message::User {
            content: vec![ContentBlock::Text(TextContent { text: content })],
        };
        let user_entry = persist::settled(user_message_id, session_id, parent_id, user_message);
        let user_at = user_entry.created_at;
        self.append(user_entry).await?;
        observer(TurnEvent::UserAppended {
            id: user_message_id,
            parent_id,
            at: user_at,
        });

        self.sessions
            .update_last_model(session_id, model.clone())
            .await?;
        let tool_specs = if tool_calling {
            self.tools.registry.specs()
        } else {
            Vec::new()
        };

        let mut leaf_id = user_message_id;
        loop {
            if cancel.is_cancelled() {
                observer(TurnEvent::TurnAborted { at: Utc::now() });
                return Ok(());
            }
            let entries = self.sessions.all_messages(session_id).await?;
            let messages = lemma_session::build_context_path(&entries, leaf_id)?;
            let messages = history::for_model(messages, tool_calling);

            let assistant_id = Uuid::new_v4();
            let placeholder = persist::placeholder(
                assistant_id,
                session_id,
                leaf_id,
                &model.model,
                model.provider_id,
                api_format,
            );
            let assistant_at = placeholder.created_at;
            self.append(placeholder).await?;
            observer(TurnEvent::AssistantStarted {
                id: assistant_id,
                parent_id: leaf_id,
                at: assistant_at,
            });

            let req = ModelRequest {
                model: model.model.clone(),
                system_prompt: Some(system_prompt.clone()),
                messages,
                tools: tool_specs.clone(),
            };
            let mut outcome =
                stream::run_stream(&self.adapter, req, tool_calling, observer, cancel).await;
            let calls_tools = tool_calling
                && outcome.stop_reason == StopReason::ToolUse
                && outcome
                    .blocks
                    .iter()
                    .any(|block| matches!(block, ContentBlock::ToolCall(_)));
            self.sessions
                .update_message(assistant_id, persist::settle(&outcome))
                .await?;

            match outcome.end {
                StepEnd::Completed => {}
                StepEnd::Failed(message) => {
                    observer(TurnEvent::TurnFailed {
                        message,
                        at: outcome.ended_at,
                    });
                    return Ok(());
                }
                StepEnd::Aborted => {
                    observer(TurnEvent::TurnAborted {
                        at: outcome.ended_at,
                    });
                    return Ok(());
                }
            }

            if !calls_tools {
                observer(TurnEvent::AssistantDone {
                    usage: outcome.usage,
                    at: outcome.ended_at,
                });
                return Ok(());
            }

            leaf_id = self
                .run_tools(session_id, assistant_id, &mut outcome, observer)
                .await?;
        }
    }

    async fn run_tools<O: Fn(TurnEvent) + Sync>(
        &self,
        session_id: Uuid,
        assistant_id: Uuid,
        outcome: &mut StepOutcome,
        observer: &O,
    ) -> Result<Uuid, LoopError> {
        outcome.finish_thinking(Utc::now());
        let mut results = Vec::new();
        for block in &mut outcome.blocks {
            let ContentBlock::ToolCall(call) = block else {
                continue;
            };
            let started_at = Utc::now();
            call.started_at = Some(started_at);
            observer(TurnEvent::ToolStarted {
                id: call.id.clone(),
                name: call.name.clone(),
                arguments: serde_json::to_string(&call.arguments).unwrap_or_default(),
                at: started_at,
            });
            let tool_outcome = self.tools.run(call).await;
            let finished_at = Utc::now();
            call.finished_at = Some(finished_at);
            observer(TurnEvent::ToolFinished {
                id: call.id.clone(),
                content: tool_outcome.text.clone(),
                is_error: tool_outcome.is_error,
                at: finished_at,
            });
            results.push(persist::tool_result(call, tool_outcome));
        }
        self.sessions
            .update_message(assistant_id, persist::settle(outcome))
            .await?;
        let mut leaf_id = assistant_id;
        for result in results {
            let result_id = Uuid::new_v4();
            let result = persist::settled(result_id, session_id, Some(leaf_id), result);
            self.append(result).await?;
            leaf_id = result_id;
        }
        Ok(leaf_id)
    }

    async fn append(&self, entry: StoredMessage) -> Result<(), LoopError> {
        let (session_id, id) = (entry.session_id, entry.id);
        self.sessions.append_message(entry).await?;
        self.sessions.update_leaf(session_id, id).await?;
        Ok(())
    }
}
