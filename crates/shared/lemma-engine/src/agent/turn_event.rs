use chrono::{DateTime, Utc};
use uuid::Uuid;

/// Progress of a running turn, reported to its observer; `at` is the server instant of the event.
///
/// `UserAppended` reports the stored user message, whose `parent_id` is `None` at the root; `AssistantStarted` an
/// assistant message that started streaming; `ToolStarted` a tool call about to run, with its arguments as JSON;
/// `TurnFailed` the failure of a model stream; and `AssistantDone` the stored final assistant message.
#[derive(Debug, Clone)]
pub enum TurnEvent {
    UserAppended { id: Uuid, parent_id: Option<Uuid>, at: DateTime<Utc> },
    AssistantStarted { id: Uuid, parent_id: Uuid, at: DateTime<Utc> },
    Delta { delta: String, at: DateTime<Utc> },
    ThinkingDelta { delta: String, at: DateTime<Utc> },
    ToolStarted { id: String, name: String, arguments: String, at: DateTime<Utc> },
    ToolFinished { id: String, content: String, is_error: bool, at: DateTime<Utc> },
    TurnAborted { at: DateTime<Utc> },
    TurnFailed { message: String, at: DateTime<Utc> },
    AssistantDone { at: DateTime<Utc> },
}
