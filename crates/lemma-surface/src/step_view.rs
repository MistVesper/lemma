use serde::{Deserialize, Serialize};

/// One row of a turn's timeline.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
#[cfg_attr(feature = "ts", derive(ts_rs::TS), ts(optional_fields))]
#[cfg_attr(feature = "uniffi", derive(uniffi::Record))]
pub struct StepView {
    /// `<message id>:<block index>` of the block the step shows.
    pub id: String,
    /// What the step does.
    pub label: StepLabel,
    /// First line of the thinking, empty before it has one; otherwise the path, command, query,
    /// or URL of the call, its JSON arguments when it has none of these, or the tool's name.
    pub argument: String,
    /// Whether `argument` reads as prose; a code font suits the others.
    pub plain_argument: bool,
    /// Whether the step runs.
    pub state: StepState,
    /// When the step started, when known.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub started_at: Option<i64>,
    /// When the step ended, when known.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub finished_at: Option<i64>,
    /// Web backend that answered.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub via: Option<String>,
    /// Whether the tool reported a failure, or the `shell` command exited with a non-zero code or
    /// was stopped.
    pub is_error: bool,
    /// Whether a later tool call of the turn succeeded after this one failed.
    pub self_healed: bool,
}

/// What a [`StepView`] does.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(tag = "case", content = "value", rename_all = "camelCase")]
#[cfg_attr(feature = "ts", derive(ts_rs::TS))]
#[cfg_attr(feature = "uniffi", derive(uniffi::Enum))]
pub enum StepLabel {
    /// The model thinks.
    Thinking,
    /// `read_file` reads a file.
    Read,
    /// `write_file` writes a file.
    Write,
    /// `shell`, named `bash` in older sessions, runs a command.
    Shell,
    /// `web_search` or the provider searches the web.
    Search,
    /// `web_fetch` reads a web page.
    Fetch,
    /// The tool with this name runs.
    Tool(String),
}

/// Whether a step runs.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
#[cfg_attr(feature = "ts", derive(ts_rs::TS))]
#[cfg_attr(feature = "uniffi", derive(uniffi::Enum))]
pub enum StepState {
    /// The step runs or waits for its turn to run; only steps of an open turn do.
    Running,
    /// The step ended.
    Done,
}

impl StepLabel {
    pub(crate) fn of_tool(name: &str) -> Self {
        match name {
            "read_file" => Self::Read,
            "write_file" => Self::Write,
            "shell" | "bash" => Self::Shell,
            "web_search" => Self::Search,
            "web_fetch" => Self::Fetch,
            _ => Self::Tool(name.to_owned()),
        }
    }

    pub(crate) fn tool_name(&self) -> Option<&str> {
        match self {
            Self::Thinking => None,
            Self::Read => Some("read_file"),
            Self::Write => Some("write_file"),
            Self::Shell => Some("shell"),
            Self::Search => Some("web_search"),
            Self::Fetch => Some("web_fetch"),
            Self::Tool(name) => Some(name),
        }
    }
}

impl StepState {
    pub(crate) fn running_if(running: bool) -> Self {
        if running { Self::Running } else { Self::Done }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_label_keeps_the_name_of_its_tool() {
        for name in [
            "read_file",
            "write_file",
            "shell",
            "web_search",
            "web_fetch",
            "custom",
        ] {
            assert_eq!(StepLabel::of_tool(name).tool_name(), Some(name));
        }
        assert_eq!(StepLabel::of_tool("bash"), StepLabel::Shell);
        assert_eq!(StepLabel::Thinking.tool_name(), None);
    }
}
