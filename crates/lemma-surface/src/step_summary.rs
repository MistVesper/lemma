use serde::{Deserialize, Serialize};

use crate::step_view::{StepLabel, StepState, StepView};
use crate::tool_argument;

/// What the collapsed steps of a turn say.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
#[cfg_attr(feature = "ts", derive(ts_rs::TS), ts(optional_fields))]
#[cfg_attr(feature = "uniffi", derive(uniffi::Record))]
pub struct StepSummary {
    /// Thinking of the turn; absent when it has none.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub thinking: Option<ThinkingSummary>,
    /// Distinct things the tools did, in the order they first happened.
    pub actions: Vec<ToolAction>,
}

/// Thinking of a turn.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
#[cfg_attr(feature = "ts", derive(ts_rs::TS), ts(optional_fields))]
#[cfg_attr(feature = "uniffi", derive(uniffi::Record))]
pub struct ThinkingSummary {
    /// Whether the model is thinking.
    pub running: bool,
    /// Milliseconds spent on finished thinking; absent when no thinking has both instants.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub total_ms: Option<i64>,
}

/// Something a tool did.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(tag = "case", content = "value", rename_all = "camelCase")]
#[cfg_attr(feature = "ts", derive(ts_rs::TS))]
#[cfg_attr(feature = "uniffi", derive(uniffi::Enum))]
pub enum ToolAction {
    /// Read the file with this name.
    Read(String),
    /// Wrote the file with this name.
    Wrote(String),
    /// Ran this command.
    Ran(String),
    /// Searched the web.
    SearchedWeb,
    /// Read a web page.
    FetchedWeb,
    /// Used the tool with this name.
    Used(String),
}

impl StepSummary {
    pub(crate) fn of(steps: &[StepView]) -> Self {
        let mut actions = Vec::new();
        for action in steps.iter().filter_map(tool_action) {
            if !actions.contains(&action) {
                actions.push(action);
            }
        }
        Self {
            thinking: thinking_summary(steps),
            actions,
        }
    }
}

fn thinking_summary(steps: &[StepView]) -> Option<ThinkingSummary> {
    let mut summary = None;
    for step in steps {
        if step.label != StepLabel::Thinking {
            continue;
        }
        let summary = summary.get_or_insert(ThinkingSummary {
            running: false,
            total_ms: None,
        });
        summary.running |= step.state == StepState::Running;
        if let (Some(started_at), Some(finished_at)) = (step.started_at, step.finished_at) {
            let spent = finished_at.saturating_sub(started_at).max(0);
            summary.total_ms = Some(summary.total_ms.unwrap_or_default() + spent);
        }
    }
    summary
}

fn tool_action(step: &StepView) -> Option<ToolAction> {
    let file_name = || tool_argument::last_path_segment(&step.argument).to_owned();
    match &step.label {
        StepLabel::Thinking => None,
        StepLabel::Read => Some(ToolAction::Read(file_name())),
        StepLabel::Write => Some(ToolAction::Wrote(file_name())),
        StepLabel::Shell => Some(ToolAction::Ran(step.argument.clone())),
        StepLabel::Search => Some(ToolAction::SearchedWeb),
        StepLabel::Fetch => Some(ToolAction::FetchedWeb),
        StepLabel::Tool(name) => Some(ToolAction::Used(name.clone())),
    }
}
