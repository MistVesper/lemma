//! Execution environment domain: the directories added to `PATH` and the variables that the
//! commands of tools run with, stored in `environment.json` in plaintext.

mod environment_error;
mod environment_rules;
mod environment_service;
mod stored_environment;

pub use environment_error::EnvironmentError;
pub use environment_service::EnvironmentService;
