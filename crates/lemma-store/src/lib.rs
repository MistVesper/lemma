//! Persistence domain: SQLite database pools, append-only JSONL session trees,
//! provider configuration and presets, and AES-256-GCM secret sealing.

pub mod crypto;
pub mod db;
#[cfg(feature = "test-util")]
pub mod fault;
pub mod provider;
pub mod session;
