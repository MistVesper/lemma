//! Persistence domain: SQLite database pools, append-only JSONL session trees,
//! provider configuration and presets, atomically replaced JSON settings files,
//! and AES-256-GCM secret sealing.

pub mod crypto;
pub mod db;
#[cfg(feature = "test-util")]
pub mod fault;
pub mod json_file;
pub mod provider;
pub mod session;
