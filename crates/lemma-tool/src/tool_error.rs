use lemma_workspace::ExecError;
use thiserror::Error;

/// Errors produced during tool argument validation and execution.
#[derive(Debug, Error)]
pub enum ToolError {
    /// Failure during tool argument validation.
    #[error("validation error: {0}")]
    Validation(String),
    /// Failure encountered within the execution environment.
    #[error("execution error: {0}")]
    Execution(String),
}

impl From<ExecError> for ToolError {
    fn from(error: ExecError) -> Self {
        match error {
            ExecError::Validation(detail) => Self::Validation(detail),
            ExecError::Execution(detail) => Self::Execution(detail),
        }
    }
}
