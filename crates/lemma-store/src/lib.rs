//! Persistence domain: append-only JSONL session trees, named workspaces, provider
//! configuration and presets, the execution environment, and atomically replaced JSON
//! settings files.

pub mod environment;
mod json_file;
pub mod provider;
pub mod session;
