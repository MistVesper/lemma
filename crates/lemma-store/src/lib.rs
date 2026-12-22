//! Persistence domain: append-only JSONL session trees,
//! provider configuration and presets, atomically replaced JSON settings files,
//! and AES-256-GCM secret sealing.

pub mod crypto;
pub mod json_file;
pub mod provider;
pub mod session;
