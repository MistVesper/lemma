use thiserror::Error;

/// Why an [`ExecEnv`](crate::ExecEnv) refused or failed an operation.
#[derive(Debug, Error)]
pub enum ExecError {
    /// A path or working directory the environment does not accept.
    #[error("validation error: {0}")]
    Validation(String),
    /// Failure of the file system or the process.
    #[error("execution error: {0}")]
    Execution(String),
}
