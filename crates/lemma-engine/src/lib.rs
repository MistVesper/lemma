//! Runtime engine: agent turn execution, ConnectRPC router, loopback HTTP server, and data-directory assembly.

pub mod agent;
mod data_dir_lock;
mod engine;
mod engine_open_error;
mod failure_log;
pub mod logging;
mod loopback_host;
mod loopback_server;
mod rpc;

pub use engine::Engine;
pub use engine_open_error::EngineOpenError;
pub use loopback_host::require_loopback_host;
pub use loopback_server::LoopbackServer;
